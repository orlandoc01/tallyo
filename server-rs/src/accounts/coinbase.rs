use anyhow::Result;
use sqlx::SqlitePool;

use crate::{
    accounts::{AccountsCreated, EventBus, LinkCoinbasePayload, SourceTable, UpdateCoinbaseKeyPayload},
    apierror::ApiError,
    clients::coinbase::{Coinbase, CoinbaseKey, CoinbaseKeyName},
};

use super::store::{coinbase_key_name, connection_by_id, create_coinbase_connection, owner_by_id, update_coinbase_key};

pub const COINBASE_KEY_FOR_OTHER_ACCOUNT: &str =
    "this API key belongs to a different Coinbase account: link it as a new connection instead";

pub struct CoinbaseService {
    pub pool: SqlitePool,
    pub client: Coinbase,
    pub events: EventBus,
}

impl CoinbaseService {
    pub async fn link(&self, key: CoinbaseKey, owner_id: i64, label: &str) -> Result<LinkCoinbasePayload> {
        anyhow::ensure!(
            owner_by_id(&self.pool, owner_id).await?.is_some(),
            ApiError::bad_input(format!("invalid owner id {owner_id}"))
        );
        self.client.accounts(&key).await?;
        let (connection, account) = create_coinbase_connection(&self.pool, &key, owner_id, label).await?;
        self.publish_sync(connection.connection.id, connection.source_id);
        Ok(LinkCoinbasePayload {
            connection: connection.connection,
            account,
        })
    }

    pub async fn update_key(&self, connection_id: i64, key: CoinbaseKey) -> Result<UpdateCoinbaseKeyPayload> {
        let not_found = || ApiError::bad_input(format!("coinbase connection {connection_id} not found"));
        let linked_name = coinbase_key_name(&self.pool, connection_id)
            .await?
            .ok_or_else(not_found)?;
        anyhow::ensure!(
            CoinbaseKeyName::try_from(linked_name)
                .ok()
                .is_none_or(|linked| key.name.may_replace(&linked)),
            ApiError::bad_input(COINBASE_KEY_FOR_OTHER_ACCOUNT)
        );
        self.client.accounts(&key).await?;
        anyhow::ensure!(update_coinbase_key(&self.pool, connection_id, &key).await?, not_found());
        let connection = connection_by_id(&self.pool, connection_id)
            .await?
            .ok_or_else(not_found)?;
        if connection.connection.is_active {
            self.publish_sync(connection_id, connection.source_id);
        }
        Ok(UpdateCoinbaseKeyPayload {
            connection: connection.connection,
        })
    }

    fn publish_sync(&self, connection_id: i64, source_id: i64) {
        self.events.publish(AccountsCreated {
            connection_id,
            provider: SourceTable::CoinbaseConnections,
            source_id,
        });
    }
}
