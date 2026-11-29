pub mod debank_mock;
pub mod plaid_mock;
pub mod simplefin_mock;
pub mod store;
pub mod transactions;

pub async fn wait_for(what: &str, mut condition: impl AsyncFnMut() -> anyhow::Result<bool>) -> anyhow::Result<()> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !condition().await? {
        anyhow::ensure!(std::time::Instant::now() < deadline, "timed out waiting for {what}");
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    Ok(())
}
