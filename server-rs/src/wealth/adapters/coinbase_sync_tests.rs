use std::sync::Arc;

use anyhow::Result;
use jsonwebtoken::{Algorithm, decode_header};
use serde_json::json;

use super::{
    coinbase::{STORED_KEY_UNREADABLE, SYNC_FAILED},
    coinbase_test_world::{SyncState, World, held},
};
use crate::{
    accounts::store as accounts_store,
    clients::coinbase::{ED25519_KEY_REJECTED, KEY_REJECTED, NO_ACCOUNTS},
    testutil::coinbase_mock::{self, UUID_KEY_NAME, account, ed25519_secret},
    wealth::{ConnectionRef, PersistSink, SyncAdapter},
};

fn failed(sync_error: &str) -> SyncState {
    SyncState {
        synced: false,
        scheduled: false,
        sync_error: Some(sync_error.to_owned()),
    }
}

const SYNCED: SyncState = SyncState {
    synced: true,
    scheduled: true,
    sync_error: None,
};

#[tokio::test]
async fn sums_accounts_per_currency_into_one_priced_snapshot_per_day() -> Result<()> {
    let world = World::new().await?;
    let mut euro_wallet = account("wallet", "EUR", "10");
    euro_wallet["currency"]["type"] = json!("fiat");
    let accounts = json!([
        account("wallet", "BTC", "0.25"),
        account("vault", "btc", "0.75"),
        account("fiat", "USD", "100.50"),
        euro_wallet,
        account("wallet", "DOGE", "0.00000000"),
        account("dex_wallet", "ETH", "5"),
        account("wallet", "NORATE", "3"),
        account("wallet", "ZERO", "3"),
        account("wallet", "MINUS", "3"),
        account("wallet", "SOL", "1"),
        account("vault", "SOL", "-3"),
    ]);
    let rates = json!({
        "BTC": "0.00002", "USD": "4", "EUR": "0.8", "ETH": "0.0005", "DOGE": "10",
        "ZERO": "0", "MINUS": "-2", "SOL": "0.01",
    });

    let first = world.sync(accounts.clone(), rates.clone()).await?;
    assert_eq!(
        first,
        [
            held("BTC", "CRYPTO", "BTC", "CRYPTOCURRENCY", 1.0, 5_000_000),
            held("EUR", "CURRENCY", "EUR", "CASH", 10.0, 1_250),
            held("MINUS", "CRYPTO", "MINUS", "CRYPTOCURRENCY", 3.0, 0),
            held("NORATE", "CRYPTO", "NORATE", "CRYPTOCURRENCY", 3.0, 0),
            held("SOL", "CRYPTO", "SOL", "CRYPTOCURRENCY", -2.0, -20_000),
            held("USD", "CURRENCY", "USD", "CASH", 100.5, 10_050),
            held("ZERO", "CRYPTO", "ZERO", "CRYPTOCURRENCY", 3.0, 0),
        ]
    );
    assert_eq!(world.sync(accounts, rates).await?, first);

    assert_eq!(world.snapshot_balances().await?, [4_991_300]);
    let (source, date, raw_payload) = sqlx::query_as::<_, (String, String, String)>(
        "SELECT source, date, raw_payload FROM account_balance_daily_snapshots",
    )
    .fetch_one(&world.pool)
    .await?;
    assert_eq!((source.as_str(), date.as_str()), ("coinbase", "2026-09-06"));
    assert!(raw_payload.contains(r#""type":"dex_wallet""#));
    let usd_name = sqlx::query_scalar::<_, String>("SELECT name FROM assets WHERE id = 1")
        .fetch_one(&world.pool)
        .await?;
    assert_eq!(usd_name, "US Dollar");
    assert_eq!(world.sync_state("org-1").await?, SYNCED);
    Ok(())
}

#[tokio::test]
async fn a_rejected_key_waits_for_the_next_schedule_slot() -> Result<()> {
    let world = World::new().await?;
    coinbase_mock::mount_rates(&world.server, json!({"USD": "1"})).await;
    coinbase_mock::mount_rejected_key_once(&world.server).await;
    coinbase_mock::mount_accounts(&world.server, json!([account("fiat", "USD", "7")])).await;
    let sink: Arc<dyn PersistSink> = Arc::new(world.sink());

    world.adapter.sync_due(Arc::clone(&sink)).await?;
    assert_eq!(
        world.sync_state("org-1").await?,
        SyncState {
            scheduled: true,
            ..failed(KEY_REJECTED)
        }
    );
    let requests = world.server.received_requests().await.unwrap().len();
    world.adapter.sync_due(sink).await?;
    assert_eq!(world.server.received_requests().await.unwrap().len(), requests);

    world
        .adapter
        .sync_connection_into(world.connection.clone(), &world.sink())
        .await?;
    assert_eq!(world.sync_state("org-1").await?, SYNCED);
    assert_eq!(world.snapshot_balances().await?, [700]);
    Ok(())
}

#[tokio::test]
async fn other_failures_store_a_generic_error_and_stay_due() -> Result<()> {
    let world = World::new().await?;
    let usd = || json!([account("fiat", "USD", "7")]);

    assert_eq!(world.failed_sync(usd(), json!({})).await?, failed(SYNC_FAILED));
    assert_eq!(
        world.failed_sync(json!([]), json!({"USD": "1"})).await?,
        failed(NO_ACCOUNTS)
    );
    let mut no_code = account("wallet", "", "1");
    no_code["currency"]["code"] = json!(" ");
    assert_eq!(
        world.failed_sync(json!([no_code]), json!({"USD": "1"})).await?,
        failed(SYNC_FAILED)
    );
    assert_eq!(
        world
            .failed_sync(json!([account("wallet", "BTC", "many")]), json!({"USD": "1"}))
            .await?,
        failed(SYNC_FAILED)
    );

    world.mount(usd(), json!({"USD": "1"})).await;
    world.adapter.sync_due(Arc::new(world.sink())).await?;
    assert_eq!(world.sync_state("org-1").await?, SYNCED);
    Ok(())
}

#[tokio::test]
async fn an_unreadable_stored_key_does_not_stop_the_other_links() -> Result<()> {
    let world = World::new().await?;
    accounts_store::create_coinbase_connection(
        &world.pool,
        &coinbase_mock::key_named("organizations/org-2/apiKeys/key-1"),
        world.owner_id,
        "",
    )
    .await?;
    sqlx::query("UPDATE coinbase_connections SET private_key = 'garbled' WHERE org_id = 'org-1'")
        .execute(&world.pool)
        .await?;
    world
        .mount(json!([account("fiat", "USD", "7")]), json!({"USD": "1"}))
        .await;

    world.adapter.sync_due(Arc::new(world.sink())).await?;

    assert_eq!(
        world.sync_state("org-1").await?,
        SyncState {
            scheduled: true,
            ..failed(STORED_KEY_UNREADABLE)
        }
    );
    assert_eq!(world.sync_state("org-2").await?, SYNCED);
    Ok(())
}

#[tokio::test]
async fn a_rejected_ed25519_key_records_the_algorithm_hint() -> Result<()> {
    let world = World::new().await?;
    sqlx::query("UPDATE coinbase_connections SET key_name = ?, private_key = ?")
        .bind(UUID_KEY_NAME)
        .bind(ed25519_secret())
        .execute(&world.pool)
        .await?;
    coinbase_mock::mount_rates(&world.server, json!({"USD": "1"})).await;
    coinbase_mock::mount_rejected_key_once(&world.server).await;

    world.adapter.sync_due(Arc::new(world.sink())).await?;

    assert_eq!(
        world.sync_state("org-1").await?,
        SyncState {
            scheduled: true,
            ..failed(ED25519_KEY_REJECTED)
        }
    );
    Ok(())
}

#[tokio::test]
async fn a_stored_ed25519_key_signs_the_sync_of_its_link() -> Result<()> {
    let world = World::new().await?;
    accounts_store::create_coinbase_connection(&world.pool, &coinbase_mock::ed25519_key(), world.owner_id, "").await?;
    world
        .mount(json!([account("fiat", "USD", "7")]), json!({"USD": "1"}))
        .await;

    world.adapter.sync_due(Arc::new(world.sink())).await?;

    assert_eq!(world.sync_state("org-1").await?, SYNCED);
    assert_eq!(world.sync_state(UUID_KEY_NAME).await?, SYNCED);
    let signed_with = world
        .server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter_map(|request| {
            request
                .headers
                .get("authorization")?
                .to_str()
                .ok()?
                .strip_prefix("Bearer ")
        })
        .map(|token| decode_header(token).map(|header| (header.alg, header.kid)))
        .collect::<Result<Vec<_>, _>>()?;
    assert!(signed_with.contains(&(Algorithm::ES256, Some(coinbase_mock::KEY_NAME.to_owned()))));
    assert!(signed_with.contains(&(Algorithm::EdDSA, Some(UUID_KEY_NAME.to_owned()))));
    Ok(())
}

#[tokio::test]
async fn an_inactive_connection_is_not_due_and_a_missing_link_fails() -> Result<()> {
    let world = World::new().await?;
    sqlx::query("UPDATE connections SET is_active = 0")
        .execute(&world.pool)
        .await?;
    world.adapter.sync_due(Arc::new(world.sink())).await?;
    assert!(world.server.received_requests().await.unwrap().is_empty());

    let missing = ConnectionRef {
        connection_id: world.connection.connection_id + 1,
        ..world.connection.clone()
    };
    assert!(world.adapter.handles(&missing));
    assert_eq!(
        world
            .adapter
            .sync_connection_into(missing.clone(), &world.sink())
            .await
            .unwrap_err()
            .to_string(),
        format!("coinbase link for connection {} not found", missing.connection_id)
    );
    Ok(())
}
