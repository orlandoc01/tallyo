use std::{sync::Arc, time::Duration};

use anyhow::Result;
use wiremock::{MockServer, ResponseTemplate};

use super::{
    LlmHealth, LlmWorker,
    tests::{categorizer, classification, configured_worker, mount_generate, stage_transactions, transaction_state},
};
use crate::{
    clients::ollama::GenerationOptions,
    database::{dbtest, queries},
    testutil::wait_for,
    transactions::store::llm_store,
};

const STALE_RESPONSE_DELAY: Duration = Duration::from_secs(3);

#[tokio::test]
async fn failure_arriving_after_enable_is_ignored_and_the_new_categorizer_gets_its_turn() -> Result<()> {
    let pool = dbtest::open().await?;
    let stale = MockServer::start().await;
    mount_generate(&stale, ResponseTemplate::new(502).set_delay(STALE_RESPONSE_DELAY)).await;
    let fresh = MockServer::start().await;
    let category_id = queries::categories_for_llm(&pool).await?[0].id;
    mount_generate(&fresh, classification(category_id)).await;
    let ids = stage_transactions(&pool, &["Coffee"]).await?;
    let worker = configured_worker(&pool, &stale.uri(), GenerationOptions::default()).await?;

    let draining = spawn_drain(&worker);
    wait_for_request(&stale).await?;
    worker
        .enable(categorizer(&pool, &fresh.uri(), GenerationOptions::default()).await?)
        .await;
    draining.await?;

    let health = worker.health_snapshot().await.health;
    assert_eq!(health.last_error, None);
    assert!(health.last_success_at.is_some());
    let state = transaction_state(&pool, ids[0]).await?;
    assert_eq!(
        (state.category_id, state.is_reviewed, state.staged_for_llm),
        (category_id, true, false)
    );
    Ok(())
}

#[tokio::test]
async fn result_arriving_after_disable_leaves_health_cleared() -> Result<()> {
    let pool = dbtest::open().await?;
    let server = MockServer::start().await;
    mount_generate(&server, ResponseTemplate::new(502).set_delay(STALE_RESPONSE_DELAY)).await;
    stage_transactions(&pool, &["Coffee"]).await?;
    let worker = configured_worker(&pool, &server.uri(), GenerationOptions::default()).await?;

    let draining = spawn_drain(&worker);
    wait_for_request(&server).await?;
    worker.disable().await;
    draining.await?;

    let snapshot = worker.health_snapshot().await;
    assert!(!snapshot.enabled);
    assert_eq!(snapshot.health, LlmHealth::default());
    assert_eq!(llm_store::count_staged(&pool).await?, 0);
    Ok(())
}

fn spawn_drain(worker: &Arc<LlmWorker>) -> tokio::task::JoinHandle<()> {
    tokio::spawn({
        let worker = Arc::clone(worker);
        async move { worker.drain().await }
    })
}

async fn wait_for_request(server: &MockServer) -> Result<()> {
    wait_for("the llm request to be in flight", async || {
        Ok(server
            .received_requests()
            .await
            .is_some_and(|requests| !requests.is_empty()))
    })
    .await
}
