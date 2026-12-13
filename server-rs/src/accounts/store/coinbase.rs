use std::collections::HashMap;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use sqlx::{Executor, Sqlite, SqlitePool};

use crate::{
    accounts::{Account, CoinbaseConnection, CoinbaseLink, ConnectionRecord, SourceTable},
    apierror::ApiError,
    clients::coinbase::CoinbaseKey,
    database::{self, queries},
};

use super::wallet_connections::{insert_wallet_connection, wallet_connection};

pub const DEFAULT_COINBASE_LABEL: &str = "Coinbase";
pub const COINBASE_ACCOUNT_ALREADY_LINKED: &str =
    "this Coinbase account is already linked: use Replace API key on its connection instead";

pub async fn create_coinbase_connection(
    pool: &SqlitePool,
    key: &CoinbaseKey,
    owner_id: i64,
    label: &str,
) -> Result<(ConnectionRecord, Account)> {
    let key_name = key.name.as_str().to_owned();
    let org_id = key.name.link_id().to_owned();
    let private_key = key.private_key.as_str().to_owned();
    let name = Some(label.trim())
        .filter(|label| !label.is_empty())
        .unwrap_or(DEFAULT_COINBASE_LABEL)
        .to_owned();
    let ids = database::with_tx(pool, |transaction| {
        Box::pin(async move {
            let coinbase_id = queries::insert_coinbase_connection(
                &mut **transaction,
                queries::InsertCoinbaseConnectionParams {
                    key_name: &key_name,
                    org_id: &org_id,
                    private_key: &private_key,
                },
            )
            .await
            .map_err(already_linked_or_internal)?
            .id;
            insert_wallet_connection(
                transaction,
                SourceTable::CoinbaseConnections,
                coinbase_id,
                &name,
                owner_id,
            )
            .await
        })
    })
    .await?;
    wallet_connection(pool, ids).await
}

/// False unless the connection is a Coinbase one.
pub async fn update_coinbase_key(pool: &SqlitePool, connection_id: i64, key: &CoinbaseKey) -> Result<bool> {
    queries::update_coinbase_key(
        pool,
        queries::UpdateCoinbaseKeyParams {
            key_name: key.name.as_str(),
            org_id: key.name.link_id(),
            private_key: key.private_key.as_str(),
            connection_id,
        },
    )
    .await
    .map(|updated| updated > 0)
    .map_err(already_linked_or_internal)
}

pub async fn coinbase_connections_by_connection_ids(
    executor: impl Executor<'_, Database = Sqlite>,
    connection_ids: &[i64],
) -> Result<HashMap<i64, CoinbaseConnection>> {
    if connection_ids.is_empty() {
        return Ok(HashMap::new());
    }
    queries::coinbase_connections(executor, queries::CoinbaseConnectionsParams { connection_ids })
        .await
        .map(|rows| rows.into_iter().map(|row| (row.connection_id, row.into())).collect())
        .context("lookup coinbase connections")
}

pub async fn coinbase_key_name(pool: &SqlitePool, connection_id: i64) -> Result<Option<String>> {
    queries::coinbase_connections(
        pool,
        queries::CoinbaseConnectionsParams {
            connection_ids: &[connection_id],
        },
    )
    .await
    .map(|rows| rows.into_iter().next().map(|row| row.key_name))
    .context("lookup coinbase key name")
}

pub async fn coinbase_link_by_connection_id(pool: &SqlitePool, connection_id: i64) -> Result<Option<CoinbaseLink>> {
    queries::coinbase_key_secrets(
        pool,
        queries::CoinbaseKeySecretsParams {
            connection_id: Some(connection_id),
            ..Default::default()
        },
    )
    .await
    .map(|rows| rows.into_iter().next().map(Into::into))
    .context("lookup coinbase link")
}

pub async fn coinbase_links_due_for_balance_sync(
    executor: impl Executor<'_, Database = Sqlite>,
    now: DateTime<Utc>,
) -> Result<Vec<CoinbaseLink>> {
    queries::coinbase_key_secrets(
        executor,
        queries::CoinbaseKeySecretsParams {
            now: Some(now.into()),
            due_only: true,
            ..Default::default()
        },
    )
    .await
    .map(|rows| rows.into_iter().map(Into::into).collect())
    .context("list coinbase links due for balance sync")
}

pub async fn set_coinbase_balance_synced(
    executor: impl Executor<'_, Database = Sqlite>,
    coinbase_id: i64,
    synced_at: DateTime<Utc>,
    next_balance_sync_at: DateTime<Utc>,
) -> Result<()> {
    queries::set_coinbase_balance_synced(
        executor,
        queries::SetCoinbaseBalanceSyncedParams {
            last_synced_at: Some(synced_at.into()),
            next_balance_sync_at: Some(next_balance_sync_at.into()),
            id: coinbase_id,
        },
    )
    .await
    .map_err(Into::into)
}

pub async fn set_coinbase_sync_error(
    executor: impl Executor<'_, Database = Sqlite>,
    coinbase_id: i64,
    sync_error: &str,
    maybe_next_balance_sync_at: Option<DateTime<Utc>>,
) -> Result<()> {
    queries::set_coinbase_sync_error(
        executor,
        queries::SetCoinbaseSyncErrorParams {
            sync_error: Some(sync_error),
            next_balance_sync_at: maybe_next_balance_sync_at.map(Into::into),
            id: coinbase_id,
        },
    )
    .await
    .map_err(Into::into)
}

pub async fn coinbase_account_id(
    executor: impl Executor<'_, Database = Sqlite>,
    coinbase_id: i64,
) -> Result<Option<i64>> {
    queries::coinbase_account_id_opt(executor, queries::CoinbaseAccountIdParams { coinbase_id })
        .await
        .map(|row| row.map(|row| row.id))
        .map_err(Into::into)
}

fn already_linked_or_internal(error: sqlx::Error) -> anyhow::Error {
    match error.as_database_error() {
        Some(database_error) if database_error.is_unique_violation() => {
            ApiError::bad_input(COINBASE_ACCOUNT_ALREADY_LINKED).into()
        }
        _ => anyhow::Error::new(error).context("store coinbase key"),
    }
}
