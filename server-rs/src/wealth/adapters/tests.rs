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
    money::Cents,
    testutil::{
        debank_mock, simplefin_mock,
        store::{create_owner, seed_evm_wallet, seed_manual_account},
    },
    utils::future::BoxFuture,
    wealth::{
        BalanceReviewUpsert, ConnectionRef, PersistEvent, PersistSink, SnapshotDecision, SnapshotDraft,
        SnapshotPersister, SnapshotRow, SyncAdapter, store,
    },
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

impl RecordingSink {
    fn only_snapshot(&self) -> SnapshotDraft {
        let events = self.events.lock().unwrap();
        let [PersistEvent::Snapshot(draft)] = events.as_slice() else {
            panic!("expected exactly one snapshot")
        };
        (**draft).clone()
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
const SHORT_FLAG_RETRY_WINDOW: Duration = Duration::from_millis(50);
const WALLET_SYNC_TIMEOUT: Duration = Duration::from_secs(30);

struct DebankWalletSync {
    pool: SqlitePool,
    result: Result<()>,
}

struct DebankWallet {
    pool: SqlitePool,
    adapter: DebankSyncAdapter,
    connection: ConnectionRef,
    account_id: i64,
}

impl DebankWallet {
    async fn seed(chain_ids: &[&str], server: &wiremock::MockServer) -> Result<Self> {
        let pool = crate::database::dbtest::open().await?;
        let owner = create_owner(&pool, "Owner").await?;
        let chain_ids = chain_ids.iter().map(ToString::to_string).collect::<Vec<_>>();
        let (connection, account) =
            accounts_store::create_evm_wallet(&pool, DEBANK_WALLET_ADDRESS, owner.id, "Wallet", &chain_ids).await?;
        accounts_store::set_evm_wallet_balance_synced(
            &pool,
            connection.source_id,
            Utc.with_ymd_and_hms(2020, 1, 1, 0, 0, 0).unwrap(),
        )
        .await?;
        let mut adapter = DebankSyncAdapter::with_client(pool.clone(), Debank::with_base_url(server.uri())?);
        adapter.fetch_retry_pause = Duration::ZERO;
        Ok(Self {
            pool,
            adapter,
            connection: ConnectionRef {
                connection_id: connection.connection.id,
                source_table: SourceTable::EvmWallets,
                source_id: connection.source_id,
            },
            account_id: account.id,
        })
    }

    async fn sync(&self, sink: &dyn PersistSink) -> Result<()> {
        tokio::time::timeout(
            WALLET_SYNC_TIMEOUT,
            self.adapter.sync_connection_into(self.connection.clone(), sink),
        )
        .await?
    }

    async fn seed_with_prior_snapshot(server: &wiremock::MockServer) -> Result<Self> {
        debank_mock::mount_wallet(
            server,
            serde_json::json!([debank_token("0xstaked", 1000.0), debank_token("0xnative", 10.0)]),
            serde_json::json!([]),
        )
        .await;
        let mut wallet = Self::seed(&["eth"], server).await?;
        wallet.adapter.flag_retry_window = SHORT_FLAG_RETRY_WINDOW;
        wallet.sync_on_day(5).await?;
        server.reset().await;
        Ok(wallet)
    }

    async fn sync_on_day(&self, day: u32) -> Result<()> {
        let now = Utc.with_ymd_and_hms(2026, 9, day, 12, 0, 0).unwrap();
        self.sync(&SnapshotPersister::new(self.pool.clone()).with_run(now.format("%F").to_string(), now))
            .await
    }

    async fn stored_snapshot(&self) -> Result<SnapshotRow> {
        Ok(store::latest_snapshot_for_account(&self.pool, self.account_id)
            .await?
            .expect("stored snapshot"))
    }
}

async fn sync_debank_wallet(
    chain_ids: &[&str],
    server: &wiremock::MockServer,
    sink: &RecordingSink,
) -> Result<DebankWalletSync> {
    let wallet = DebankWallet::seed(chain_ids, server).await?;
    let result = wallet.sync(sink).await;
    Ok(DebankWalletSync {
        pool: wallet.pool,
        result,
    })
}

fn price_jump_debank_tokens() -> serde_json::Value {
    serde_json::json!([
        {"id":"0xstaked","symbol":"USDC","name":"USD Coin","amount":1000.0,"price":100.0,"usd_value":100000.0},
        debank_token("0xnative", 10.0)
    ])
}

async fn balance_list_fetches(server: &wiremock::MockServer) -> usize {
    server
        .received_requests()
        .await
        .unwrap_or_default()
        .iter()
        .filter(|request| request.url.path() == "/token/balance_list")
        .count()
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

#[tokio::test]
async fn debank_wallet_comes_out_clean_when_a_re_fetch_returns_the_prior_price() -> Result<()> {
    let server = wiremock::MockServer::start().await;
    let wallet = DebankWallet::seed_with_prior_snapshot(&server).await?;
    for _ in 0..2 {
        debank_mock::mount_once(&server, "/token/balance_list", price_jump_debank_tokens()).await;
    }
    debank_mock::mount_wallet(
        &server,
        serde_json::json!([debank_token("0xstaked", 900.0), debank_token("0xnative", 10.0)]),
        serde_json::json!([]),
    )
    .await;
    let sink = recording_sink();

    wallet.sync(&sink).await?;

    assert_eq!(balance_list_fetches(&server).await, 4);
    let draft = sink.only_snapshot();
    assert_eq!(draft.decision, SnapshotDecision::Clean);
    assert!(!draft.snapshot.flagged);
    assert_eq!(draft.snapshot.balance_usd, Cents(91_000));
    assert!(draft.review.is_none());
    Ok(())
}

#[tokio::test]
async fn debank_wallet_in_review_flags_again_without_retrying_until_the_prior_price_returns() -> Result<()> {
    let server = wiremock::MockServer::start().await;
    let wallet = DebankWallet::seed_with_prior_snapshot(&server).await?;
    debank_mock::mount_wallet(&server, price_jump_debank_tokens(), serde_json::json!([])).await;

    wallet.sync_on_day(6).await?;

    let flagged = wallet.stored_snapshot().await?;
    assert_eq!(flagged.date, "2026-09-06");
    assert!(flagged.flagged);
    assert_eq!(flagged.balance_usd, Cents(101_000));
    let reviews = store::in_review_balance_reviews(&wallet.pool).await?;
    assert_eq!(reviews.len(), 1);
    assert_eq!(reviews[0].account.id, wallet.account_id);
    assert_eq!(reviews[0].flagged_snapshot_count, 1);
    assert_eq!(reviews[0].provider_balance_usd, Cents(10_001_000));
    assert_eq!(balance_list_fetches(&server).await, 4);

    wallet.sync_on_day(7).await?;

    let flagged_again = wallet.stored_snapshot().await?;
    assert_eq!(flagged_again.date, "2026-09-07");
    assert!(flagged_again.flagged);
    assert_eq!(flagged_again.balance_usd, Cents(101_000));
    let reviews = store::in_review_balance_reviews(&wallet.pool).await?;
    assert_eq!(reviews.len(), 1);
    assert_eq!(reviews[0].flagged_snapshot_count, 2);
    assert_eq!(balance_list_fetches(&server).await, 6);

    server.reset().await;
    debank_mock::mount_wallet(
        &server,
        serde_json::json!([debank_token("0xstaked", 900.0), debank_token("0xnative", 10.0)]),
        serde_json::json!([]),
    )
    .await;
    wallet.sync_on_day(8).await?;

    let clean = wallet.stored_snapshot().await?;
    assert_eq!(clean.date, "2026-09-08");
    assert!(!clean.flagged);
    assert_eq!(clean.balance_usd, Cents(91_000));
    assert!(store::in_review_balance_reviews(&wallet.pool).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn debank_wallet_carries_forward_a_price_jump_an_approved_review_covers() -> Result<()> {
    let server = wiremock::MockServer::start().await;
    let wallet = DebankWallet::seed_with_prior_snapshot(&server).await?;
    debank_mock::mount_wallet(&server, price_jump_debank_tokens(), serde_json::json!([])).await;
    wallet.sync_on_day(6).await?;
    let review = store::in_review_balance_reviews(&wallet.pool).await?.pop().unwrap();
    store::approve_balance_review(&wallet.pool, review.id).await?;
    server.reset().await;
    debank_mock::mount_wallet(&server, price_jump_debank_tokens(), serde_json::json!([])).await;
    let sink = recording_sink();

    wallet.sync(&sink).await?;

    assert_eq!(balance_list_fetches(&server).await, 2);
    let draft = sink.only_snapshot();
    assert_eq!(draft.decision, SnapshotDecision::ApprovedCarryForward);
    assert!(draft.snapshot.flagged);
    assert!(draft.review.is_none());
    Ok(())
}

#[tokio::test]
async fn debank_wallet_retries_despite_another_account_being_in_review() -> Result<()> {
    let server = wiremock::MockServer::start().await;
    let wallet = DebankWallet::seed_with_prior_snapshot(&server).await?;
    let other_owner = create_owner(&wallet.pool, "Other").await?;
    let other_account = seed_manual_account(&wallet.pool, &other_owner, "Account").await?;
    store::upsert_balance_review(
        &wallet.pool,
        BalanceReviewUpsert {
            account_id: other_account.id,
            first_flagged_date: "2026-09-05".to_owned(),
            latest_flagged_date: "2026-09-05".to_owned(),
            flagged_snapshot_count: 1,
            provider_balance_usd: Cents(200),
            carry_forward_balance_usd: Cents(100),
            flag_reason: "other".to_owned(),
        },
    )
    .await?;
    debank_mock::mount_wallet(&server, price_jump_debank_tokens(), serde_json::json!([])).await;
    let sink = recording_sink();

    wallet.sync(&sink).await?;

    assert_eq!(balance_list_fetches(&server).await, 4);
    assert_eq!(sink.only_snapshot().decision, SnapshotDecision::Flagged);
    Ok(())
}

#[tokio::test]
async fn debank_wallet_flags_a_price_jump_that_persists_through_the_retry_window() -> Result<()> {
    let server = wiremock::MockServer::start().await;
    let wallet = DebankWallet::seed_with_prior_snapshot(&server).await?;
    debank_mock::mount_wallet(&server, price_jump_debank_tokens(), serde_json::json!([])).await;
    let sink = recording_sink();

    wallet.sync(&sink).await?;

    assert_eq!(balance_list_fetches(&server).await, 4);
    let draft = sink.only_snapshot();
    assert_eq!(draft.decision, SnapshotDecision::Flagged);
    assert_eq!(draft.snapshot.balance_usd, Cents(101_000));
    assert_eq!(
        draft.snapshot.flag_reason,
        "price eth:0xstaked 1.00→100.00 exceeds 100.0x deviation threshold"
    );
    let mut carried = draft
        .snapshot
        .holdings
        .iter()
        .map(|holding| (holding.identifier.as_str(), holding.price))
        .collect::<Vec<_>>();
    carried.sort_unstable_by_key(|(identifier, _)| *identifier);
    assert_eq!(carried, [("eth:0xnative", Some(1.0)), ("eth:0xstaked", Some(1.0))]);
    let review = draft.review.as_ref().expect("balance review");
    assert_eq!(review.provider_balance_usd, Cents(10_001_000));
    assert_eq!(review.carry_forward_balance_usd, Cents(101_000));
    assert_eq!(debank_wallets_due(&wallet.pool, &sink).await?, 0);
    Ok(())
}
