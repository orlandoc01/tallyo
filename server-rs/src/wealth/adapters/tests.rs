use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use anyhow::Result;
use chrono::{DateTime, TimeZone, Utc};
use sqlx::SqlitePool;
use tokio_util::sync::CancellationToken;

use super::{
    DebankSyncAdapter, SimpleFinSyncAdapter,
    debank_agreement::{MAX_FETCHES_PER_REQUEST, NO_AGREEMENT},
};
use crate::{
    accounts::{AccountType, SourceTable, UpsertAccount, store as accounts_store},
    clients::{debank::Debank, simplefin::SimpleFinClient},
    testutil::{
        debank_mock, simplefin_mock,
        store::{create_owner, seed_evm_wallet},
    },
    utils::future::BoxFuture,
    wealth::{ConnectionRef, PersistEvent, PersistSink, SyncAdapter},
};

struct RecordingSink {
    now: DateTime<Utc>,
    events: Mutex<Vec<PersistEvent>>,
}

impl PersistSink for RecordingSink {
    fn now(&self) -> DateTime<Utc> {
        self.now
    }
    fn today(&self) -> &str {
        "2026-09-06"
    }
    fn persist<'a>(&'a self, event: PersistEvent) -> BoxFuture<'a, Result<()>> {
        self.events.lock().unwrap().push(event);
        Box::pin(async { Ok(()) })
    }
}

#[tokio::test]
async fn simplefin_connection_syncs_through_the_http_client() -> Result<()> {
    let pool = crate::database::dbtest::open().await?;
    let owner = create_owner(&pool, "Owner").await?;
    let server = wiremock::MockServer::start().await;
    let access_url = simplefin_mock::access_url(&server);
    simplefin_mock::mount_accounts(
        &server,
        serde_json::json!({
            "accounts":[
                {"id":"simplefin-account","balance":"12.34","currency":"USD"},
                {"id":"simplefin-investment","balance":"5.00","balance-date":1700000000,"currency":"USD","holdings":[
                    {"id":"holding","symbol":"SPAXX","description":"Money market fund","shares":"10","market_value":"10.00","currency":"USD"}
                ]}
            ]
        }),
    )
    .await;
    let token = accounts_store::create_simple_fin_access_token(&pool, &access_url, owner.id, "Bridge").await?;
    let (source_id, connection_id) = accounts_store::link_simple_fin_connection(
        &pool,
        &crate::accounts::simplefin_types::UpsertSimpleFinConnectionParams {
            external_id: "simplefin-connection".to_owned(),
            access_token_id: token.id,
            org_id: None,
            org_domain: None,
            org_url: None,
            sfin_url: None,
            logo_url: None,
            name: "Bridge".to_owned(),
            owner_id: owner.id,
        },
    )
    .await?;
    accounts_store::upsert_account(
        &pool,
        &UpsertAccount {
            external_id: "simplefin-account".to_owned(),
            connection_id: Some(connection_id),
            owner_id: owner.id,
            name: "Checking".to_owned(),
            account_type: AccountType::Depository,
            subtype: None,
            mask: None,
            notes: None,
            closed: false,
            hidden: false,
            needs_review: false,
        },
    )
    .await?;
    accounts_store::upsert_account(
        &pool,
        &UpsertAccount {
            external_id: "simplefin-investment".to_owned(),
            connection_id: Some(connection_id),
            owner_id: owner.id,
            name: "Investment".to_owned(),
            account_type: AccountType::Investment,
            subtype: None,
            mask: None,
            notes: None,
            closed: false,
            hidden: false,
            needs_review: false,
        },
    )
    .await?;
    let adapter = SimpleFinSyncAdapter::with_client(pool, SimpleFinClient::unrestricted()?);
    let sink = recording_sink();

    adapter
        .sync_connection_into(
            ConnectionRef {
                connection_id,
                source_table: SourceTable::SimpleFinConnections,
                source_id,
            },
            &sink,
        )
        .await?;
    let events = sink.events.lock().unwrap();
    assert_eq!(events.len(), 2);
    let PersistEvent::Snapshot(investment) = &events[1] else {
        panic!("expected investment snapshot")
    };
    assert_eq!(investment.snapshot.balance_usd.0, 1000);
    assert_eq!(investment.snapshot.holdings.len(), 1);
    assert!(
        investment
            .snapshot
            .raw_payload
            .as_deref()
            .is_some_and(|raw| raw.contains("simplefin-investment"))
    );
    assert_eq!(
        investment.snapshot.holdings[0]
            .asset
            .as_ref()
            .and_then(|asset| asset.last_price_at),
        Utc.timestamp_opt(1_700_000_000, 0).single(),
    );
    Ok(())
}

#[tokio::test]
async fn simplefin_due_sync_continues_after_an_invalid_token_and_accepts_partial_responses() -> Result<()> {
    let pool = crate::database::dbtest::open().await?;
    let owner = create_owner(&pool, "Owner").await?;
    let server = wiremock::MockServer::start().await;
    let access_url = simplefin_mock::access_url(&server);
    simplefin_mock::mount_accounts(
        &server,
        serde_json::json!({
            "errlist":[{"conn_id":"unavailable","message":"temporarily unavailable"}],
            "accounts":[{"id":"simplefin-account","balance":"12.34","currency":"USD"}]
        }),
    )
    .await;
    accounts_store::create_simple_fin_access_token(&pool, "not an access url", owner.id, "Broken").await?;
    let token = accounts_store::create_simple_fin_access_token(&pool, &access_url, owner.id, "Bridge").await?;
    let (_, connection_id) = accounts_store::link_simple_fin_connection(
        &pool,
        &crate::accounts::simplefin_types::UpsertSimpleFinConnectionParams {
            external_id: "simplefin-connection".to_owned(),
            access_token_id: token.id,
            org_id: None,
            org_domain: None,
            org_url: None,
            sfin_url: None,
            logo_url: None,
            name: "Bridge".to_owned(),
            owner_id: owner.id,
        },
    )
    .await?;
    accounts_store::upsert_account(
        &pool,
        &UpsertAccount {
            external_id: "simplefin-account".to_owned(),
            connection_id: Some(connection_id),
            owner_id: owner.id,
            name: "Checking".to_owned(),
            account_type: AccountType::Depository,
            subtype: None,
            mask: None,
            notes: None,
            closed: false,
            hidden: false,
            needs_review: false,
        },
    )
    .await?;
    let sink = Arc::new(recording_sink());
    let now = sink.now;
    let adapter = SimpleFinSyncAdapter::with_client(pool.clone(), SimpleFinClient::unrestricted()?);

    adapter.sync_due(sink.clone()).await?;

    assert_eq!(sink.events.lock().unwrap().len(), 1);
    assert_eq!(
        accounts_store::simple_fin_token_secrets_due(&pool, crate::accounts::SimpleFinTokenSecretKind::Balance, now)
            .await?
            .len(),
        1
    );
    Ok(())
}

fn recording_sink() -> RecordingSink {
    RecordingSink {
        now: Utc.with_ymd_and_hms(2026, 9, 6, 12, 0, 0).unwrap(),
        events: Mutex::new(Vec::new()),
    }
}

const DEBANK_WALLET_ADDRESS: &str = "0x1111111111111111111111111111111111111111";

struct DebankWalletSync {
    pool: SqlitePool,
    result: Result<()>,
}

async fn sync_debank_wallet(
    chain_ids: &[&str],
    server: &wiremock::MockServer,
    sink: &RecordingSink,
) -> Result<DebankWalletSync> {
    let pool = crate::database::dbtest::open().await?;
    let owner = create_owner(&pool, "Owner").await?;
    let chain_ids = chain_ids.iter().map(ToString::to_string).collect::<Vec<_>>();
    let (connection, _) =
        accounts_store::create_evm_wallet(&pool, DEBANK_WALLET_ADDRESS, owner.id, "Wallet", &chain_ids).await?;
    accounts_store::set_evm_wallet_balance_synced(
        &pool,
        connection.source_id,
        Utc.with_ymd_and_hms(2020, 1, 1, 0, 0, 0).unwrap(),
    )
    .await?;
    let mut adapter = DebankSyncAdapter::with_client(pool.clone(), Debank::with_base_url(server.uri())?);
    adapter.fetch_retry_pause = Duration::ZERO;
    let result = adapter
        .sync_connection_into(
            ConnectionRef {
                connection_id: connection.connection.id,
                source_table: SourceTable::EvmWallets,
                source_id: connection.source_id,
            },
            sink,
        )
        .await;
    Ok(DebankWalletSync { pool, result })
}

async fn debank_wallets_due(pool: &SqlitePool, sink: &RecordingSink) -> Result<usize> {
    Ok(accounts_store::evm_wallets_due_for_balance_sync(pool, sink.now)
        .await?
        .len())
}

fn debank_token(id: &str, amount: f64) -> serde_json::Value {
    serde_json::json!({"id":id,"symbol":"USDC","name":"USD Coin","amount":amount,"price":1.0,"usd_value":amount})
}

fn debank_project(pool_id: &str, net_usd_value: f64) -> serde_json::Value {
    serde_json::json!({
        "id":"project",
        "name":"Project",
        "portfolio_item_list":[{
            "pool":{"id":pool_id,"chain":"eth"},
            "detail":{"description":"USDC"},
            "stats":{"net_usd_value":net_usd_value}
        }]
    })
}

fn assert_snapshot_holdings(sink: &RecordingSink, identifiers: &[&str], foreign_id: &str) {
    let events = sink.events.lock().unwrap();
    assert_eq!(events.len(), 1);
    let PersistEvent::Snapshot(snapshot) = &events[0] else {
        panic!("expected snapshot")
    };
    assert_eq!(
        snapshot
            .snapshot
            .holdings
            .iter()
            .map(|holding| holding.identifier.as_str())
            .collect::<Vec<_>>(),
        identifiers
    );
    let raw_payload = snapshot.snapshot.raw_payload.as_deref().expect("raw payload");
    for identifier in identifiers {
        let (_, token_id) = identifier.split_once(':').expect("chain:token identifier");
        assert!(raw_payload.contains(token_id), "{token_id}");
    }
    assert!(!raw_payload.contains(foreign_id));
}

#[tokio::test]
async fn debank_wallet_syncs_selected_chain_balances_through_the_http_client() -> Result<()> {
    let server = wiremock::MockServer::start().await;
    debank_mock::mount_wallet(
        &server,
        serde_json::json!([debank_token("0xtoken", 2.0)]),
        serde_json::json!([debank_project("pool", 3.0)]),
    )
    .await;
    debank_mock::mount(
        &server,
        "/token",
        serde_json::json!({"id":"pool","chain":"eth","symbol":"USDC","name":"USD Coin","price":1.0}),
    )
    .await;
    let sink = recording_sink();

    let DebankWalletSync { pool, result } = sync_debank_wallet(&["eth"], &server, &sink).await?;

    result?;
    assert_eq!(debank_wallets_due(&pool, &sink).await?, 0);
    let events = sink.events.lock().unwrap();
    let PersistEvent::Snapshot(snapshot) = &events[0] else {
        panic!("expected snapshot")
    };
    assert_eq!(snapshot.snapshot.holdings.len(), 2);
    let project = snapshot
        .snapshot
        .holdings
        .iter()
        .find(|holding| holding.line_type == "PROJECT_TOKEN")
        .expect("project holding");
    assert_eq!(project.token_symbol.as_deref(), Some("USDC"));
    assert_eq!(project.token_name.as_deref(), Some("USD Coin"));
    assert_eq!(project.price, Some(1.0));
    assert!(
        snapshot
            .snapshot
            .raw_payload
            .as_deref()
            .is_some_and(|raw| raw.contains("projects"))
    );
    Ok(())
}

#[tokio::test]
async fn debank_due_sync_limits_in_flight_wallet_requests() -> Result<()> {
    let pool = crate::database::dbtest::open().await?;
    let owner = create_owner(&pool, "Owner").await?;
    for index in 1..=5 {
        let (connection, _) = seed_evm_wallet(&pool, &owner, &format!("0x{index:040x}")).await?;
        accounts_store::set_evm_wallet_balance_synced(
            &pool,
            connection.source_id,
            Utc.with_ymd_and_hms(2020, 1, 1, 0, 0, 0).unwrap(),
        )
        .await?;
    }
    let server = wiremock::MockServer::start().await;
    debank_mock::mount_delayed(
        &server,
        "/token/balance_list",
        serde_json::json!([]),
        Duration::from_secs(7),
    )
    .await;
    debank_mock::mount(&server, "/portfolio/project_list", serde_json::json!([])).await;
    let cancellation = CancellationToken::new();
    let mut adapter = DebankSyncAdapter::with_client_and_cancellation(
        pool,
        Debank::with_base_url(server.uri())?,
        cancellation.clone(),
    );
    adapter.fetch_retry_pause = Duration::ZERO;
    let sink: Arc<dyn PersistSink> = Arc::new(recording_sink());
    let sync = tokio::spawn(async move { adapter.sync_due(sink).await });

    tokio::time::sleep(Duration::from_millis(6500)).await;
    let requests = server.received_requests().await.unwrap_or_default();
    let balance_requests = requests
        .iter()
        .filter(|request| request.url.path() == "/token/balance_list")
        .count();
    assert_eq!(balance_requests, 4);

    cancellation.cancel();
    sync.await??;
    Ok(())
}

#[tokio::test]
async fn debank_wallet_discards_a_foreign_first_token_list() -> Result<()> {
    let server = wiremock::MockServer::start().await;
    debank_mock::mount_once(
        &server,
        "/token/balance_list",
        serde_json::json!([debank_token("0xforeign", 5.0)]),
    )
    .await;
    debank_mock::mount_wallet(
        &server,
        serde_json::json!([debank_token("0xtoken", 2.0)]),
        serde_json::json!([]),
    )
    .await;
    let sink = recording_sink();

    sync_debank_wallet(&["eth"], &server, &sink).await?.result?;

    assert_snapshot_holdings(&sink, &["eth:0xtoken"], "0xforeign");
    Ok(())
}

#[tokio::test]
async fn debank_wallet_discards_a_foreign_first_project_list() -> Result<()> {
    let server = wiremock::MockServer::start().await;
    debank_mock::mount_once(
        &server,
        "/portfolio/project_list",
        serde_json::json!([debank_project("0xforeign", 3.0)]),
    )
    .await;
    debank_mock::mount_wallet(
        &server,
        serde_json::json!([]),
        serde_json::json!([debank_project("0xpool", 3.0)]),
    )
    .await;
    let sink = recording_sink();

    sync_debank_wallet(&["eth"], &server, &sink).await?.result?;

    assert_snapshot_holdings(&sink, &["eth:0xpool"], "0xforeign");
    Ok(())
}

#[tokio::test]
async fn debank_wallet_is_not_emptied_by_two_contentless_token_lists() -> Result<()> {
    let server = wiremock::MockServer::start().await;
    for contentless in [
        serde_json::json!([]),
        serde_json::json!([{"id":"0xforeign","symbol":"USDC","amount":1.0,"price":0.0}]),
    ] {
        debank_mock::mount_once(&server, "/token/balance_list", contentless).await;
    }
    debank_mock::mount_wallet(
        &server,
        serde_json::json!([debank_token("0xtoken", 2.0)]),
        serde_json::json!([]),
    )
    .await;
    let sink = recording_sink();

    sync_debank_wallet(&["eth"], &server, &sink).await?.result?;

    assert_snapshot_holdings(&sink, &["eth:0xtoken"], "0xforeign");
    Ok(())
}

#[tokio::test]
async fn debank_wallet_is_not_emptied_by_two_contentless_project_lists() -> Result<()> {
    let server = wiremock::MockServer::start().await;
    for contentless in [
        serde_json::json!([]),
        serde_json::json!([debank_project("0xforeign", 0.01)]),
    ] {
        debank_mock::mount_once(&server, "/portfolio/project_list", contentless).await;
    }
    debank_mock::mount_wallet(
        &server,
        serde_json::json!([]),
        serde_json::json!([debank_project("0xpool", 3.0)]),
    )
    .await;
    let sink = recording_sink();

    sync_debank_wallet(&["eth"], &server, &sink).await?.result?;

    assert_snapshot_holdings(&sink, &["eth:0xpool"], "0xforeign");
    Ok(())
}

#[tokio::test]
async fn debank_wallet_agrees_on_each_selected_chain_separately() -> Result<()> {
    let server = wiremock::MockServer::start().await;
    debank_mock::mount_chain_tokens_once(&server, "base", serde_json::json!([debank_token("0xforeign", 5.0)])).await;
    debank_mock::mount_chain_tokens(&server, "eth", serde_json::json!([debank_token("0xtoken", 2.0)])).await;
    debank_mock::mount_chain_tokens(&server, "base", serde_json::json!([debank_token("0xbasetoken", 4.0)])).await;
    debank_mock::mount(&server, "/portfolio/project_list", serde_json::json!([])).await;
    let sink = recording_sink();

    sync_debank_wallet(&["eth", "base"], &server, &sink).await?.result?;

    assert_snapshot_holdings(&sink, &["base:0xbasetoken", "eth:0xtoken"], "0xforeign");
    let requests = server.received_requests().await.unwrap_or_default();
    let token_list_fetches = |chain_id: &str| {
        requests
            .iter()
            .filter(|request| {
                request
                    .url
                    .query_pairs()
                    .any(|(name, value)| name == "chain" && value == chain_id)
            })
            .count()
    };
    assert_eq!(token_list_fetches("eth"), 2);
    assert_eq!(token_list_fetches("base"), 3);
    Ok(())
}

#[tokio::test]
async fn debank_wallet_sync_fails_without_a_snapshot_when_token_lists_never_agree() -> Result<()> {
    let server = wiremock::MockServer::start().await;
    for index in 1..=MAX_FETCHES_PER_REQUEST {
        debank_mock::mount_once(
            &server,
            "/token/balance_list",
            serde_json::json!([debank_token(&format!("0xtoken{index}"), 2.0)]),
        )
        .await;
    }
    debank_mock::mount(&server, "/portfolio/project_list", serde_json::json!([])).await;
    let sink = recording_sink();

    let DebankWalletSync { pool, result } = sync_debank_wallet(&["eth"], &server, &sink).await?;

    assert_eq!(
        result.unwrap_err().to_string(),
        format!(
            "{NO_AGREEMENT}: token list on chain eth for {DEBANK_WALLET_ADDRESS} after {MAX_FETCHES_PER_REQUEST} fetches"
        )
    );
    assert!(sink.events.lock().unwrap().is_empty());
    assert_eq!(debank_wallets_due(&pool, &sink).await?, 1);
    Ok(())
}

#[tokio::test]
async fn debank_wallet_sync_fails_without_a_snapshot_when_project_lists_never_agree() -> Result<()> {
    let server = wiremock::MockServer::start().await;
    debank_mock::mount(&server, "/token/balance_list", serde_json::json!([])).await;
    for index in 1..=MAX_FETCHES_PER_REQUEST {
        debank_mock::mount_once(
            &server,
            "/portfolio/project_list",
            serde_json::json!([debank_project(&format!("0xpool{index}"), 3.0)]),
        )
        .await;
    }
    let sink = recording_sink();

    let DebankWalletSync { pool, result } = sync_debank_wallet(&["eth"], &server, &sink).await?;

    assert_eq!(
        result.unwrap_err().to_string(),
        format!("{NO_AGREEMENT}: project list for {DEBANK_WALLET_ADDRESS} after {MAX_FETCHES_PER_REQUEST} fetches")
    );
    assert!(sink.events.lock().unwrap().is_empty());
    assert_eq!(debank_wallets_due(&pool, &sink).await?, 1);
    Ok(())
}
