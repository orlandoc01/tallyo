use std::{sync::Arc, time::Duration};

use anyhow::Result;
use chrono::{TimeZone, Utc};
use serde_json::json;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

use super::LlmWorker;
use crate::{
    clients::{llm::GenerationOptions, openai::OpenaiClient},
    database::{dbtest, queries},
    money::Cents,
    testutil::{llm_classification, openai_mock, transactions},
    transactions::{
        llm::{Confidence, LlmCategorizer, LlmClient, LlmResult},
        store::llm_store,
    },
};

const UNREACHABLE_URL: &str = "http://localhost:11434";

#[tokio::test]
async fn requires_high_confidence_to_override_a_pfc2_match() -> Result<()> {
    let pool = dbtest::open().await?;
    let categories = queries::categories_for_llm(&pool).await?;
    let original_category_id = categories[0].id;
    let target_category_id = categories
        .iter()
        .find(|category| category.id != original_category_id)
        .expect("seeded distinct category")
        .id;
    let account_id = transactions::account(&pool, "checking").await?;
    let transaction_id = transactions::transaction(
        &pool,
        "Coffee",
        account_id,
        original_category_id,
        Cents(500),
        Utc.with_ymd_and_hms(2026, 9, 6, 12, 0, 0).unwrap(),
    )
    .await?;
    sqlx::query("UPDATE transactions SET pfc2_categorized = 1 WHERE id = ?")
        .bind(transaction_id)
        .execute(&pool)
        .await?;
    let worker = LlmWorker::new(pool.clone());
    let pfc2_matches = [(transaction_id, true)].into_iter().collect();

    worker
        .apply_results(
            vec![LlmResult {
                transaction_id,
                category_id: target_category_id,
                category_name: "Target".to_owned(),
                confidence: Confidence::Medium,
            }],
            &pfc2_matches,
        )
        .await?;
    assert_eq!(
        transaction_state(&pool, transaction_id).await?.category_id,
        original_category_id
    );

    worker
        .apply_results(
            vec![LlmResult {
                transaction_id,
                category_id: target_category_id,
                category_name: "Target".to_owned(),
                confidence: Confidence::High,
            }],
            &pfc2_matches,
        )
        .await?;
    assert_eq!(
        transaction_state(&pool, transaction_id).await?.category_id,
        target_category_id
    );
    Ok(())
}

#[tokio::test]
async fn disabling_waits_for_in_flight_staging() -> Result<()> {
    let pool = dbtest::open().await?;
    let worker = configured_worker(&pool, UNREACHABLE_URL, GenerationOptions::default()).await?;
    stage_transactions(&pool, &["Coffee"]).await?;

    let staging = worker.staging_guard().await;
    let mut disabling = tokio::spawn({
        let worker = Arc::clone(&worker);
        async move { worker.set_categorizer(None).await }
    });
    assert!(
        tokio::time::timeout(Duration::from_millis(20), &mut disabling)
            .await
            .is_err()
    );
    drop(staging);

    disabling.await??;
    assert_eq!(llm_store::count_staged(&pool).await?, 0);
    Ok(())
}

#[tokio::test]
async fn disabling_waits_for_reprocess_staging() -> Result<()> {
    let pool = dbtest::open().await?;
    let worker = configured_worker(&pool, UNREACHABLE_URL, GenerationOptions::default()).await?;
    let account_id = transactions::account(&pool, "checking").await?;
    transactions::transaction(
        &pool,
        "Coffee",
        account_id,
        0,
        Cents(500),
        Utc.with_ymd_and_hms(2026, 9, 6, 12, 0, 0).unwrap(),
    )
    .await?;

    let connection = pool.acquire().await?;
    let reprocess = tokio::spawn({
        let worker = Arc::clone(&worker);
        async move { worker.reprocess_uncategorized().await }
    });
    tokio::task::yield_now().await;
    let mut disabling = tokio::spawn({
        let worker = Arc::clone(&worker);
        async move { worker.set_categorizer(None).await }
    });
    assert!(
        tokio::time::timeout(Duration::from_millis(20), &mut disabling)
            .await
            .is_err()
    );
    drop(connection);

    assert_eq!(reprocess.await??, 1);
    disabling.await??;
    assert_eq!(llm_store::count_staged(&pool).await?, 0);
    Ok(())
}

#[tokio::test]
async fn categorizes_staged_transactions_through_an_openai_compatible_backend() -> Result<()> {
    let pool = dbtest::open().await?;
    let server = MockServer::start().await;
    let category_id = queries::categories_for_llm(&pool).await?[0].id;
    openai_mock::mount_chat_completion(&server, openai_mock::classification(category_id)).await;
    let ids = stage_transactions(&pool, &["Coffee"]).await?;
    let worker = openai_worker(&pool, &openai_mock::base_url(&server)).await?;

    worker.drain().await;

    let health = worker.health_snapshot().await.health;
    assert_eq!(health.last_error, None);
    assert!(health.last_success_at.is_some());
    assert_eq!(
        transaction_state(&pool, ids[0]).await?,
        TransactionState {
            category_id,
            is_reviewed: true,
            pfc2_categorized: false,
            staged_for_llm: false,
        }
    );
    assert_eq!(
        openai_mock::sent_authorization(&server).await,
        [Some(format!("Bearer {}", openai_mock::API_KEY))]
    );
    Ok(())
}

#[tokio::test]
async fn failed_openai_compatible_connection_check_records_the_error() -> Result<()> {
    let pool = dbtest::open().await?;
    let server = MockServer::start().await;
    openai_mock::mount_chat_completion(&server, ResponseTemplate::new(401)).await;
    let worker = openai_worker(&pool, &openai_mock::base_url(&server)).await?;

    worker.drain().await;

    let snapshot = worker.health_snapshot().await;
    assert!(snapshot.enabled);
    assert_eq!(
        snapshot.health.last_error.as_deref(),
        Some("llm connection check: openai-compatible returned 401")
    );
    assert_eq!(snapshot.health.last_success_at, None);
    Ok(())
}

async fn openai_worker(pool: &sqlx::SqlitePool, base_url: &str) -> Result<Arc<LlmWorker>> {
    let worker = Arc::new(LlmWorker::new(pool.clone()));
    worker
        .enable(LlmCategorizer {
            client: LlmClient::OpenaiCompatible(OpenaiClient::new(
                base_url,
                "test",
                Some(openai_mock::API_KEY.to_owned()),
                GenerationOptions::default(),
            )?),
            categories: llm_store::categories_for_llm(pool).await?,
        })
        .await;
    Ok(worker)
}

pub(super) async fn categorizer(
    pool: &sqlx::SqlitePool,
    base_url: &str,
    options: GenerationOptions,
) -> Result<LlmCategorizer> {
    LlmCategorizer::new(pool, base_url, "test", options).await
}

pub(super) async fn configured_worker(
    pool: &sqlx::SqlitePool,
    base_url: &str,
    options: GenerationOptions,
) -> Result<Arc<LlmWorker>> {
    let worker = Arc::new(LlmWorker::new(pool.clone()));
    worker.enable(categorizer(pool, base_url, options).await?).await;
    Ok(worker)
}

// Returned in processing order: the worker drains newest datetime first.
pub(super) async fn stage_transactions(pool: &sqlx::SqlitePool, names: &[&str]) -> Result<Vec<i64>> {
    let account_id = transactions::account(pool, "checking").await?;
    let mut ids = Vec::with_capacity(names.len());
    for (index, name) in names.iter().enumerate() {
        let datetime = Utc.with_ymd_and_hms(2026, 9, 6, 12, 0, 0).unwrap() - chrono::Duration::hours(index as i64);
        ids.push(transactions::transaction(pool, name, account_id, 0, Cents(500), datetime).await?);
    }
    llm_store::stage_uncategorized(pool).await?;
    Ok(ids)
}

pub(super) async fn mount_generate(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("POST"))
        .and(path("/api/generate"))
        .respond_with(response)
        .mount(server)
        .await;
}

pub(super) fn classification(category_id: i64) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({"response": llm_classification(category_id)}))
}

#[derive(Debug, PartialEq, sqlx::FromRow)]
pub(super) struct TransactionState {
    pub(super) category_id: i64,
    pub(super) is_reviewed: bool,
    pub(super) pfc2_categorized: bool,
    pub(super) staged_for_llm: bool,
}

pub(super) async fn transaction_state(pool: &sqlx::SqlitePool, id: i64) -> Result<TransactionState> {
    Ok(sqlx::query_as(
        "SELECT category_id, is_reviewed, pfc2_categorized, staged_for_llm FROM transactions WHERE id = ?",
    )
    .bind(id)
    .fetch_one(pool)
    .await?)
}
