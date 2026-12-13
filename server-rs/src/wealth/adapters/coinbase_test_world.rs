use anyhow::Result;
use chrono::{TimeZone, Utc};
use serde_json::Value;
use sqlx::SqlitePool;
use wiremock::MockServer;

use super::CoinbaseSyncAdapter;
use crate::{
    accounts::{SourceTable, store as accounts_store},
    clients::coinbase::Coinbase,
    database::dbtest,
    testutil::{coinbase_mock, store::create_owner},
    wealth::{ConnectionRef, SnapshotPersister, SyncAdapter},
};

pub(super) struct World {
    pub(super) pool: SqlitePool,
    pub(super) server: MockServer,
    pub(super) adapter: CoinbaseSyncAdapter,
    pub(super) connection: ConnectionRef,
    pub(super) account_id: i64,
    pub(super) owner_id: i64,
}

#[derive(Debug, PartialEq, sqlx::FromRow)]
pub(super) struct Held {
    code: String,
    asset_type: String,
    identifier: String,
    classifier: String,
    quantity: f64,
    pub(super) value_usd_cents: i64,
}

#[derive(Debug, PartialEq, sqlx::FromRow)]
pub(super) struct SyncState {
    pub(super) synced: bool,
    pub(super) scheduled: bool,
    pub(super) sync_error: Option<String>,
}

impl World {
    pub(super) async fn new() -> Result<Self> {
        let pool = dbtest::open().await?;
        let server = MockServer::start().await;
        let owner = create_owner(&pool, "alex").await?;
        let (connection, account) =
            accounts_store::create_coinbase_connection(&pool, &coinbase_mock::key(), owner.id, "").await?;
        Ok(Self {
            adapter: CoinbaseSyncAdapter::with_client(pool.clone(), Coinbase::with_base_url(server.uri())?),
            connection: ConnectionRef {
                connection_id: connection.connection.id,
                source_table: SourceTable::CoinbaseConnections,
                source_id: connection.source_id,
            },
            account_id: account.id,
            owner_id: owner.id,
            pool,
            server,
        })
    }

    pub(super) fn sink(&self) -> SnapshotPersister {
        SnapshotPersister::new(self.pool.clone())
            .with_run("2026-09-06", Utc.with_ymd_and_hms(2026, 9, 6, 12, 0, 0).unwrap())
    }

    pub(super) async fn mount(&self, accounts: Value, rates: Value) {
        self.server.reset().await;
        coinbase_mock::mount_accounts(&self.server, accounts).await;
        coinbase_mock::mount_rates(&self.server, rates).await;
    }

    pub(super) async fn sync(&self, accounts: Value, rates: Value) -> Result<Vec<Held>> {
        self.mount(accounts, rates).await;
        self.adapter
            .sync_connection_into(self.connection.clone(), &self.sink())
            .await?;
        self.held().await
    }

    pub(super) async fn held(&self) -> Result<Vec<Held>> {
        Ok(sqlx::query_as(
            "SELECT s.source_id AS code, a.asset_type, a.identifier, a.classifier, h.quantity, h.value_usd_cents
             FROM asset_daily_holdings h
             JOIN assets a ON a.id = h.asset_id
             JOIN asset_adapter_sources s ON s.asset_id = a.id AND s.source_adapter = 'coinbase'
             WHERE h.account_id = ?
             ORDER BY s.source_id",
        )
        .bind(self.account_id)
        .fetch_all(&self.pool)
        .await?)
    }

    pub(super) async fn sync_state(&self, org_id: &str) -> Result<SyncState> {
        Ok(sqlx::query_as(
            "SELECT last_synced_at IS NOT NULL AS synced, next_balance_sync_at IS NOT NULL AS scheduled, sync_error
             FROM coinbase_connections WHERE org_id = ?",
        )
        .bind(org_id)
        .fetch_one(&self.pool)
        .await?)
    }

    pub(super) async fn snapshot_balances(&self) -> Result<Vec<i64>> {
        Ok(
            sqlx::query_scalar("SELECT balance_usd_cents FROM account_balance_daily_snapshots WHERE account_id = ?")
                .bind(self.account_id)
                .fetch_all(&self.pool)
                .await?,
        )
    }

    pub(super) async fn failed_sync(&self, accounts: Value, rates: Value) -> Result<SyncState> {
        assert!(self.sync(accounts, rates).await.is_err());
        assert!(self.snapshot_balances().await?.is_empty());
        self.sync_state("org-1").await
    }
}

pub(super) fn held(
    code: &str,
    asset_type: &str,
    identifier: &str,
    classifier: &str,
    quantity: f64,
    cents: i64,
) -> Held {
    Held {
        code: code.to_owned(),
        asset_type: asset_type.to_owned(),
        identifier: identifier.to_owned(),
        classifier: classifier.to_owned(),
        quantity,
        value_usd_cents: cents,
    }
}

pub(super) struct SeedAsset<'a> {
    pub(super) asset_type: &'a str,
    pub(super) identifier: &'a str,
    pub(super) classifier: &'a str,
    pub(super) tracking: Option<(&'a str, f64)>,
}

pub(super) const PLAIN: SeedAsset<'static> = SeedAsset {
    asset_type: "OTHER",
    identifier: "",
    classifier: "PUBLIC",
    tracking: None,
};

impl World {
    pub(super) async fn asset(&self, seed: SeedAsset<'_>) -> Result<i64> {
        Ok(sqlx::query_scalar(
            "INSERT INTO assets (asset_type, identifier, classifier, tracking_ticker, tracking_multiplier, name)
             VALUES (?, ?, ?, ?, ?, 'Seeded') RETURNING id",
        )
        .bind(seed.asset_type)
        .bind(seed.identifier)
        .bind(seed.classifier)
        .bind(seed.tracking.map(|(ticker, _)| ticker))
        .bind(seed.tracking.map_or(1.0, |(_, multiplier)| multiplier))
        .fetch_one(&self.pool)
        .await?)
    }

    pub(super) async fn crypto(&self, identifier: &str) -> Result<i64> {
        self.asset(SeedAsset {
            asset_type: "CRYPTO",
            identifier,
            ..PLAIN
        })
        .await
    }

    pub(super) async fn tracked(&self, identifier: &str, ticker: &str, multiplier: f64) -> Result<i64> {
        self.asset(SeedAsset {
            identifier,
            tracking: Some((ticker, multiplier)),
            ..PLAIN
        })
        .await
    }

    pub(super) async fn adapter_source(&self, asset_id: i64, adapter: &str, source_id: &str) -> Result<()> {
        sqlx::query("INSERT INTO asset_adapter_sources (asset_id, source_adapter, source_id) VALUES (?, ?, ?)")
            .bind(asset_id)
            .bind(adapter)
            .bind(source_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub(super) async fn name_and_price(&self, asset_id: i64) -> Result<(String, Option<f64>)> {
        Ok(sqlx::query_as("SELECT name, last_price FROM assets WHERE id = ?")
            .bind(asset_id)
            .fetch_one(&self.pool)
            .await?)
    }
}
