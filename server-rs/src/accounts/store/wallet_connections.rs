use anyhow::{Context, Result, anyhow};
use sqlx::{SqliteConnection, SqlitePool};

use crate::{
    accounts::{Account, AccountType, ConnectionRecord, SourceTable},
    database::queries,
    utils::random::hex_id,
};

use super::{account_by_id, connection_by_id};

pub(super) struct WalletConnectionIds {
    connection_id: i64,
    account_id: i64,
}

pub(super) async fn insert_wallet_connection(
    transaction: &mut SqliteConnection,
    source_table: SourceTable,
    source_id: i64,
    name: &str,
    owner_id: i64,
) -> Result<WalletConnectionIds> {
    let source_table = source_table.to_string();
    let connection_id = queries::upsert_connection(
        &mut *transaction,
        queries::UpsertConnectionParams {
            source_table: &source_table,
            source_id,
            name: Some(name),
            owner_id,
        },
    )
    .await
    .context("insert connection")?
    .id;
    let account_type = AccountType::CryptoWallet.to_string();
    let account_id = queries::insert_linked_account(
        transaction,
        queries::InsertLinkedAccountParams {
            external_id: &hex_id(),
            connection_id: Some(connection_id),
            owner_id,
            name,
            r#type: &account_type,
        },
    )
    .await
    .context("insert wallet account")?
    .id;
    Ok(WalletConnectionIds {
        connection_id,
        account_id,
    })
}

pub(super) async fn wallet_connection(
    pool: &SqlitePool,
    ids: WalletConnectionIds,
) -> Result<(ConnectionRecord, Account)> {
    let WalletConnectionIds {
        connection_id,
        account_id,
    } = ids;
    let connection = connection_by_id(pool, connection_id)
        .await?
        .ok_or_else(|| anyhow!("connection {connection_id} not found"))?;
    let account = account_by_id(pool, account_id)
        .await?
        .ok_or_else(|| anyhow!("account {account_id} not found"))?;
    Ok((connection, account))
}
