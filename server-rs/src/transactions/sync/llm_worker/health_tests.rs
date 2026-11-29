use anyhow::Result;
use serde_json::json;
use wiremock::{MockServer, ResponseTemplate};

use super::{
    LlmHealth,
    tests::{
        TransactionState, categorizer, classification, configured_worker, mount_generate, stage_transactions,
        transaction_state,
    },
};
use crate::{
    clients::ollama::GenerationOptions,
    database::{dbtest, queries},
    transactions::store::llm_store,
};

#[tokio::test]
async fn failed_run_records_error_and_releases_staged_rows_unchanged() -> Result<()> {
    let pool = dbtest::open().await?;
    let server = MockServer::start().await;
    mount_generate(&server, ResponseTemplate::new(502)).await;
    let category_id = queries::categories_for_llm(&pool).await?[0].id;
    let ids = stage_transactions(&pool, &["Coffee", "Groceries"]).await?;
    sqlx::query("UPDATE transactions SET category_id = ?, is_reviewed = 1, pfc2_categorized = 1 WHERE id = ?")
        .bind(category_id)
        .bind(ids[0])
        .execute(&pool)
        .await?;
    let worker = configured_worker(&pool, &server.uri(), GenerationOptions::default()).await?;

    worker.drain().await;

    let health = worker.health_snapshot().await.health;
    assert_eq!(health.last_error.as_deref(), Some("ollama returned 502"));
    assert!(health.last_error_at.is_some());
    assert_eq!(health.last_success_at, None);
    assert_eq!(
        transaction_state(&pool, ids[0]).await?,
        TransactionState {
            category_id,
            is_reviewed: true,
            pfc2_categorized: true,
            staged_for_llm: false,
        }
    );
    assert_eq!(transaction_state(&pool, ids[1]).await?, released(0, false));
    Ok(())
}

#[tokio::test]
async fn successful_run_clears_the_error_and_empty_run_keeps_health() -> Result<()> {
    let pool = dbtest::open().await?;
    let server = MockServer::start().await;
    mount_generate(&server, ResponseTemplate::new(502)).await;
    let category_id = queries::categories_for_llm(&pool).await?[0].id;
    let worker = configured_worker(&pool, &server.uri(), GenerationOptions::default()).await?;
    stage_transactions(&pool, &["Coffee"]).await?;
    worker.drain().await;
    let failed = worker.health_snapshot().await.health;
    assert!(failed.last_error.is_some());

    worker.drain().await;
    assert_eq!(worker.health_snapshot().await.health, failed);

    server.reset().await;
    mount_generate(&server, classification(category_id)).await;
    llm_store::stage_uncategorized(&pool).await?;
    worker.drain().await;
    let health = worker.health_snapshot().await.health;
    assert_eq!(health.last_error, None);
    assert_eq!(health.last_error_at, None);
    assert!(health.last_success_at.is_some());
    assert_eq!(llm_store::count_staged(&pool).await?, 0);
    Ok(())
}

#[tokio::test]
async fn enable_clears_the_error_and_disable_clears_everything() -> Result<()> {
    let pool = dbtest::open().await?;
    let server = MockServer::start().await;
    mount_generate(&server, ResponseTemplate::new(502)).await;
    let worker = configured_worker(&pool, &server.uri(), GenerationOptions::default()).await?;
    stage_transactions(&pool, &["Coffee"]).await?;
    worker.drain().await;
    let failed = worker.health_snapshot().await.health;
    assert!(failed.last_error.is_some());

    worker
        .enable(categorizer(&pool, &server.uri(), GenerationOptions::default()).await?)
        .await;
    let health = worker.health_snapshot().await.health;
    assert_eq!(health, LlmHealth::default());

    llm_store::stage_uncategorized(&pool).await?;
    worker.drain().await;
    assert!(worker.health_snapshot().await.health.last_error.is_some());
    worker.disable().await;
    let snapshot = worker.health_snapshot().await;
    assert!(!snapshot.enabled);
    assert_eq!(snapshot.health, LlmHealth::default());
    Ok(())
}

#[tokio::test]
async fn later_batch_failure_keeps_earlier_batches_and_releases_the_rest() -> Result<()> {
    let pool = dbtest::open().await?;
    let server = MockServer::start().await;
    let category_id = queries::categories_for_llm(&pool).await?[0].id;
    wiremock::Mock::given(wiremock::matchers::method("POST"))
        .and(wiremock::matchers::path("/api/generate"))
        .respond_with(classification(category_id))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    mount_generate(&server, ResponseTemplate::new(502)).await;
    let ids = stage_transactions(&pool, &["Coffee", "Groceries", "Gas"]).await?;
    let options = GenerationOptions {
        batch_size: 1,
        ..GenerationOptions::default()
    };
    let worker = configured_worker(&pool, &server.uri(), options).await?;

    worker.drain().await;

    assert!(worker.health_snapshot().await.health.last_error.is_some());
    assert_eq!(transaction_state(&pool, ids[0]).await?, released(category_id, true));
    assert_eq!(transaction_state(&pool, ids[1]).await?, released(0, false));
    assert_eq!(transaction_state(&pool, ids[2]).await?, released(0, false));
    Ok(())
}

#[tokio::test]
async fn unparseable_output_is_a_failure() -> Result<()> {
    let pool = dbtest::open().await?;
    let server = MockServer::start().await;
    mount_generate(
        &server,
        ResponseTemplate::new(200).set_body_json(json!({"response": "I think this is a grocery store"})),
    )
    .await;
    let ids = stage_transactions(&pool, &["Coffee"]).await?;
    let worker = configured_worker(&pool, &server.uri(), GenerationOptions::default()).await?;

    worker.drain().await;

    let health = worker.health_snapshot().await.health;
    assert!(
        health
            .last_error
            .as_deref()
            .unwrap_or_default()
            .starts_with("decode llm classifications"),
        "{health:?}"
    );
    assert_eq!(transaction_state(&pool, ids[0]).await?, released(0, false));
    Ok(())
}

#[test]
fn long_errors_are_truncated_on_a_char_boundary() {
    let mut health = LlmHealth::default();
    health.record_failure(&anyhow::anyhow!("{}", "é".repeat(400)));
    assert_eq!(health.last_error.as_deref(), Some("é".repeat(300).as_str()));
}

fn released(category_id: i64, is_reviewed: bool) -> TransactionState {
    TransactionState {
        category_id,
        is_reviewed,
        pfc2_categorized: false,
        staged_for_llm: false,
    }
}

#[tokio::test]
async fn failed_connection_check_with_nothing_staged_records_the_error() -> Result<()> {
    let pool = dbtest::open().await?;
    let server = MockServer::start().await;
    mount_generate(&server, ResponseTemplate::new(502)).await;
    let worker = configured_worker(&pool, &server.uri(), GenerationOptions::default()).await?;

    worker.drain().await;

    let health = worker.health_snapshot().await.health;
    assert_eq!(
        health.last_error.as_deref(),
        Some("llm connection check: ollama returned 502")
    );
    assert_eq!(health.last_success_at, None);
    Ok(())
}

#[tokio::test]
async fn connection_check_runs_once_per_enable() -> Result<()> {
    let pool = dbtest::open().await?;
    let server = MockServer::start().await;
    mount_generate(&server, classification(0)).await;
    let worker = configured_worker(&pool, &server.uri(), GenerationOptions::default()).await?;

    worker.drain().await;
    worker.drain().await;

    assert!(worker.health_snapshot().await.health.last_success_at.is_some());
    assert_eq!(server.received_requests().await.map(|requests| requests.len()), Some(1));

    worker
        .enable(categorizer(&pool, &server.uri(), GenerationOptions::default()).await?)
        .await;
    worker.drain().await;

    assert_eq!(server.received_requests().await.map(|requests| requests.len()), Some(2));
    Ok(())
}
