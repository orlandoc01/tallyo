use std::{collections::HashMap, sync::Arc};

use anyhow::{Result, anyhow};
use futures_util::{StreamExt, TryStreamExt, stream};
use sqlx::SqlitePool;

use crate::{
    accounts::{CoinbaseLink, SourceTable, store as accounts_store},
    apierror::ApiError,
    clients::coinbase::{Account, Coinbase, is_key_rejected},
    money::Cents,
    utils::future::BoxFuture,
    wealth::{
        AccountBalanceSnapshot, ConnectionRef, PersistEvent, PersistSink, SnapshotDecision, SnapshotDraft, SyncAdapter,
        SyncerId, next_balance_sync_after, store,
    },
};

use super::{
    coinbase_assets::{AssetMatch, CurrencyBalance, asset_match, currency_balances, holding},
    debank::NEW_ASSET_DUST_THRESHOLD_USD,
    plaid::empty_anchor,
};

pub(super) const SYNC_FAILED: &str = "Coinbase sync failed; it will be retried automatically";
pub(super) const STORED_KEY_UNREADABLE: &str = "the stored Coinbase API key can no longer be read: replace the API key";

const USD: &str = "USD";

type UsdRates = HashMap<String, f64>;

#[derive(Clone)]
pub struct CoinbaseSyncAdapter {
    pool: SqlitePool,
    client: Coinbase,
}

impl CoinbaseSyncAdapter {
    pub fn with_client(pool: SqlitePool, client: Coinbase) -> Self {
        Self { pool, client }
    }

    async fn sync_link(
        &self,
        link: &CoinbaseLink,
        cron: &str,
        usd_rates: &Result<UsdRates>,
        sink: &dyn PersistSink,
    ) -> Result<()> {
        let Err(error) = self.sync_balances(link, usd_rates, sink).await else {
            return accounts_store::set_coinbase_balance_synced(
                &self.pool,
                link.id,
                sink.now(),
                next_balance_sync_after(cron, sink.now())?,
            )
            .await;
        };
        tracing::error!(coinbase_id = link.id, error = %format_args!("{error:#}"), "coinbase balance sync failed");
        let message = error
            .downcast_ref::<ApiError>()
            .map_or(SYNC_FAILED, |api_error| api_error.message.as_str());
        // A key only the user can fix waits for the next schedule slot; anything else stays due for the next tick.
        let maybe_next_sync_at = (is_key_rejected(&error) || message == STORED_KEY_UNREADABLE)
            .then(|| next_balance_sync_after(cron, sink.now()).ok())
            .flatten();
        if let Err(record_error) =
            accounts_store::set_coinbase_sync_error(&self.pool, link.id, message, maybe_next_sync_at).await
        {
            tracing::error!(coinbase_id = link.id, error = %record_error, "record coinbase sync error failed");
        }
        Err(error)
    }

    async fn sync_balances(
        &self,
        link: &CoinbaseLink,
        usd_rates: &Result<UsdRates>,
        sink: &dyn PersistSink,
    ) -> Result<()> {
        let key = link.key.as_ref().map_err(|error| {
            anyhow::Error::new(ApiError::bad_input(STORED_KEY_UNREADABLE)).context(format!("{error:#}"))
        })?;
        let usd_rates = usd_rates
            .as_ref()
            .map_err(|error| anyhow!("fetch coinbase exchange rates: {error:#}"))?;
        let account_id = accounts_store::coinbase_account_id(&self.pool, link.id)
            .await?
            .ok_or_else(|| anyhow!("account for coinbase connection {} not found", link.id))?;
        let accounts = self.client.accounts(key).await?;
        let snapshot = self.build_snapshot(account_id, &accounts, usd_rates, sink).await?;
        sink.persist(PersistEvent::Snapshot(Box::new(SnapshotDraft {
            snapshot,
            decision: SnapshotDecision::Clean,
            anchor: empty_anchor(),
            review: None,
            provider_state: None,
            carry_usd: Cents::default(),
        })))
        .await
    }

    async fn build_snapshot(
        &self,
        account_id: i64,
        accounts: &[Account],
        usd_rates: &UsdRates,
        sink: &dyn PersistSink,
    ) -> Result<AccountBalanceSnapshot> {
        let pool = &self.pool;
        let resolved: Vec<(CurrencyBalance, AssetMatch)> = stream::iter(currency_balances(accounts)?)
            .then(|balance| async move {
                let found = asset_match(pool, &balance).await?;
                anyhow::Ok((balance, found))
            })
            .try_collect()
            .await?;
        warn_codes_sharing_an_asset(&resolved);
        let holdings: Vec<_> = resolved
            .into_iter()
            .filter_map(|(balance, found)| {
                let maybe_price = usd_price(usd_rates, &balance.code);
                let unknown_dust = found.existing().is_none()
                    && maybe_price.is_some_and(|price| (balance.quantity * price).abs() < NEW_ASSET_DUST_THRESHOLD_USD);
                (!unknown_dust).then(|| holding(balance, &found, maybe_price, sink.now()))
            })
            .inspect(|holding| {
                if holding.price.is_none() {
                    tracing::warn!(
                        code = holding.identifier,
                        "coinbase: no known USD price; holding valued at zero"
                    );
                }
            })
            .collect();
        Ok(AccountBalanceSnapshot {
            account_id,
            wallet_address: String::new(),
            source: self.source().to_string(),
            date: sink.today().to_owned(),
            synced_at: sink.now().to_rfc3339(),
            balance_usd: holdings
                .iter()
                .map(|holding| Cents::from_dollars(holding.value_usd))
                .sum(),
            raw_payload: Some(serde_json::to_string(accounts)?),
            holdings,
            flagged: false,
            flag_reason: String::new(),
        })
    }
}

// Coinbase quotes how many units one dollar buys, so the USD price is the inverse of the rate.
fn usd_price(usd_rates: &UsdRates, code: &str) -> Option<f64> {
    if code == USD {
        return Some(1.0);
    }
    usd_rates
        .get(code)
        .map(|rate| 1.0 / rate)
        .filter(|price| price.is_finite() && *price > 0.0)
}

// The persister folds holdings of one asset into a single row.
fn warn_codes_sharing_an_asset(resolved: &[(CurrencyBalance, AssetMatch)]) {
    resolved
        .iter()
        .filter_map(|(balance, found)| Some((found.existing()?.asset.id, balance.code.as_str())))
        .fold(
            HashMap::<i64, Vec<&str>>::new(),
            |mut codes_by_asset, (asset_id, code)| {
                codes_by_asset.entry(asset_id).or_default().push(code);
                codes_by_asset
            },
        )
        .into_iter()
        .filter(|(_, codes)| codes.len() > 1)
        .for_each(|(asset_id, codes)| {
            tracing::warn!(
                asset_id,
                ?codes,
                "coinbase: several currencies resolve to one asset; folding their holdings"
            );
        });
}

impl SyncAdapter for CoinbaseSyncAdapter {
    fn source(&self) -> SyncerId {
        SyncerId::Coinbase
    }

    fn handles(&self, connection: &ConnectionRef) -> bool {
        connection.source_table == SourceTable::CoinbaseConnections
    }

    fn sync_due<'a>(&'a self, sink: Arc<dyn PersistSink>) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let links = accounts_store::coinbase_links_due_for_balance_sync(&self.pool, sink.now()).await?;
            if links.is_empty() {
                return Ok(());
            }
            let cron = store::required_balance_sync_schedule_cron(&self.pool, self.source()).await?;
            let usd_rates = self.client.usd_rates().await;
            for link in links {
                self.sync_link(&link, &cron, &usd_rates, sink.as_ref()).await.ok();
            }
            Ok(())
        })
    }

    fn sync_connection_into<'a>(
        &'a self,
        connection: ConnectionRef,
        sink: &'a dyn PersistSink,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let link = accounts_store::coinbase_link_by_connection_id(&self.pool, connection.connection_id)
                .await?
                .ok_or_else(|| anyhow!("coinbase link for connection {} not found", connection.connection_id))?;
            let cron = store::required_balance_sync_schedule_cron(&self.pool, self.source()).await?;
            let usd_rates = self.client.usd_rates().await;
            self.sync_link(&link, &cron, &usd_rates, sink).await
        })
    }
}
