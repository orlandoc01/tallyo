use anyhow::Context as _;
use async_graphql::{Context, Error, Result};
use chrono::{DateTime, Utc};

use super::{
    Resolver, load,
    loaders::{
        AccountKey, AccountLastSyncedAtKey, AccountLatestSnapshotKey, AssetKey, CoinbaseConnectionKey, ConnectionKey,
        CreditCardDetailsKey, EvmWalletKey, ItemAccountsKey, PlaidCredentialKey, PlaidItemKey, SimpleFinConnectionKey,
        SimpleFinConnectionsByTokenKey,
    },
};
use crate::{
    accounts::{Account, AccountType, Connection, PlaidItem, SimpleFinAccessToken, SourceTable, store as accounts},
    admin::PlaidCredential,
    schema::{
        AccountDetails, AccountResolvers, AccountSnapshot, AccountWealthProperty, ConnectionProvider,
        ConnectionResolvers, CreditCardDetails, EvmWallet, PlaidItemResolvers, RealEstateAssetDetails,
        SimpleFinAccessTokenResolvers, SimpleFinConnection,
    },
    wealth::AssetType,
};

/// Account with the institution and card details the MCP projections flatten in.
#[derive(Clone, Debug, PartialEq)]
pub struct HydratedAccount {
    pub account: Account,
    pub institution_name: Option<String>,
    pub credit_card: Option<CreditCardDetails>,
}

impl Resolver {
    pub async fn hydrate_accounts(&self, accounts: Vec<Account>) -> anyhow::Result<Vec<HydratedAccount>> {
        let account_ids = accounts.iter().map(|account| account.id).collect::<Vec<_>>();
        let mut records = accounts::accounts_by_ids(&self.pool, &account_ids)
            .await
            .context("load account records")?;
        let mut details = accounts::credit_card_details_by_account_ids(&self.pool, &account_ids)
            .await
            .context("load credit card details")?;
        Ok(accounts
            .into_iter()
            .map(|account| HydratedAccount {
                institution_name: records.remove(&account.id).and_then(|record| record.institution_name),
                credit_card: (account.r#type == AccountType::Credit)
                    .then(|| details.remove(&account.id))
                    .flatten(),
                account,
            })
            .collect())
    }
}

impl AccountResolvers for Account {
    async fn connection(&self, ctx: &Context<'_>) -> Result<Option<Connection>> {
        let Some(connection_id) = connection_id(ctx, self.id).await? else {
            return Ok(None);
        };
        Ok(load(ctx, ConnectionKey(connection_id))
            .await?
            .map(|record| record.connection))
    }

    async fn details(&self, ctx: &Context<'_>) -> Result<Option<AccountDetails>> {
        if self.r#type != AccountType::Credit {
            return Ok(None);
        }
        Ok(load(ctx, CreditCardDetailsKey(self.id))
            .await?
            .map(AccountDetails::CreditCardDetails))
    }

    async fn type_locked(&self, _ctx: &Context<'_>) -> Result<bool> {
        Ok(self.r#type == AccountType::Property || (!self.manual && self.r#type == AccountType::CryptoWallet))
    }

    async fn last_synced_at(&self, ctx: &Context<'_>) -> Result<Option<DateTime<Utc>>> {
        load(ctx, AccountLastSyncedAtKey(self.id)).await
    }

    async fn latest_snapshot(&self, ctx: &Context<'_>) -> Result<Option<AccountSnapshot>> {
        load(ctx, AccountLatestSnapshotKey(self.id)).await
    }

    async fn account_wealth_property(&self, ctx: &Context<'_>) -> Result<Option<AccountWealthProperty>> {
        if self.r#type != AccountType::Property {
            return Ok(None);
        }
        let Some(connection_id) = connection_id(ctx, self.id).await? else {
            return Ok(None);
        };
        let Some(connection) = load(ctx, ConnectionKey(connection_id))
            .await?
            .filter(|connection| connection.source_table == SourceTable::Assets)
        else {
            return Ok(None);
        };
        Ok(load(ctx, AssetKey(connection.source_id))
            .await?
            .filter(|asset| asset.asset.asset_type == AssetType::RealEstate)
            .and_then(|asset| asset.address)
            .map(|address| AccountWealthProperty::RealEstateAssetDetails(RealEstateAssetDetails { address })))
    }
}

async fn connection_id(ctx: &Context<'_>, account_id: i64) -> Result<Option<i64>> {
    Ok(load(ctx, AccountKey(account_id))
        .await?
        .and_then(|record| record.connection_id))
}

impl ConnectionResolvers for Connection {
    async fn provider(&self, ctx: &Context<'_>) -> Result<Option<ConnectionProvider>> {
        let Some(connection) = load(ctx, ConnectionKey(self.id)).await? else {
            return Err(Error::new(format!("connection {} not found", self.id)));
        };
        let provider = match connection.source_table {
            SourceTable::PlaidItems => load(ctx, PlaidItemKey(connection.source_id))
                .await?
                .map(|record| ConnectionProvider::PlaidItem(record.item))
                .ok_or_else(|| Error::new(format!("plaid item {} not found", connection.source_id)))?,
            SourceTable::EvmWallets => load(ctx, EvmWalletKey(self.id))
                .await?
                .map(|wallet| {
                    ConnectionProvider::EvmWallet(EvmWallet {
                        address: wallet.address,
                        chain_ids: wallet.chain_ids,
                    })
                })
                .ok_or_else(|| Error::new(format!("evm wallet for connection {} not found", self.id)))?,
            SourceTable::SimpleFinConnections => load(ctx, SimpleFinConnectionKey(connection.source_id))
                .await?
                .map(ConnectionProvider::SimpleFinConnection)
                .ok_or_else(|| Error::new(format!("simplefin connection {} not found", connection.source_id)))?,
            SourceTable::CoinbaseConnections => load(ctx, CoinbaseConnectionKey(self.id))
                .await?
                .map(ConnectionProvider::CoinbaseConnection)
                .ok_or_else(|| Error::new(format!("coinbase connection {} not found", self.id)))?,
            SourceTable::Assets => return Ok(None),
        };
        Ok(Some(provider))
    }
}

impl PlaidItemResolvers for PlaidItem {
    async fn credential(&self, ctx: &Context<'_>) -> Result<PlaidCredential> {
        let item = load(ctx, PlaidItemKey(self.id))
            .await?
            .ok_or_else(|| Error::new(format!("plaid item {} not found", self.id)))?;
        load(ctx, PlaidCredentialKey(item.credential_id))
            .await?
            .ok_or_else(|| Error::new(format!("plaid credential {} not found", item.credential_id)))
    }

    async fn accounts(&self, ctx: &Context<'_>) -> Result<Vec<Account>> {
        Ok(load(ctx, ItemAccountsKey(self.id)).await?.unwrap_or_default())
    }
}

impl SimpleFinAccessTokenResolvers for SimpleFinAccessToken {
    async fn connections(&self, ctx: &Context<'_>) -> Result<Vec<SimpleFinConnection>> {
        Ok(load(ctx, SimpleFinConnectionsByTokenKey(self.id))
            .await?
            .unwrap_or_default())
    }
}
