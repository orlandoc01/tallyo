use std::sync::Arc;

use anyhow::Result;
use async_graphql::{ServerError, Variables};
use serde_json::{Value, json};
use wiremock::MockServer;

use super::{Fixture, all_scopes, code, global_id, request, seed};
use crate::{
    accounts::{CoinbaseService, SourceTable, store::DEFAULT_COINBASE_LABEL},
    clients::coinbase::Coinbase,
    graph::{GraphSchema, Resolver, build_schema},
    ids::GlobalIdType,
    testutil::coinbase_mock::{self, KEY_NAME, account, private_pem},
};

pub(super) const LINK: &str = r#"mutation($input: LinkCoinbaseInput!) {
    linkCoinbase(input: $input) {
        connection { id name isActive provider { __typename ... on CoinbaseConnection { keyName lastSyncedAt syncError } } }
        account { name type manual typeLocked }
    }
}"#;
const UPDATE_KEY: &str = r#"mutation($input: UpdateCoinbaseKeyInput!) {
    updateCoinbaseKey(input: $input) {
        connection { id provider { ... on CoinbaseConnection { keyName syncError } } }
    }
}"#;
pub(super) const ROTATED_KEY_NAME: &str = "organizations/org-1/apiKeys/key-2";
pub(super) const OTHER_ORG_KEY_NAME: &str = "organizations/org-2/apiKeys/key-1";

pub(super) struct World {
    pub(super) fixture: Fixture,
    pub(super) server: MockServer,
    pub(super) resolver: Resolver,
    schema: GraphSchema,
}

#[derive(Debug, PartialEq, sqlx::FromRow)]
pub(super) struct StoredKey {
    key_name: String,
    private_key: String,
    sync_error: Option<String>,
    pub(super) due: bool,
}

impl World {
    pub(super) async fn new() -> Result<Self> {
        let fixture = seed().await?;
        let server = MockServer::start().await;
        let base = fixture.resolver();
        let resolver = Resolver {
            coinbase: Arc::new(CoinbaseService {
                pool: fixture.pool.clone(),
                client: Coinbase::with_base_url(server.uri())?,
                events: base.coinbase.events.clone(),
            }),
            ..base
        };
        Ok(Self {
            schema: build_schema(resolver.clone()),
            fixture,
            server,
            resolver,
        })
    }

    pub(super) async fn accepting_keys() -> Result<Self> {
        let world = Self::new().await?;
        coinbase_mock::mount_accounts(&world.server, json!([account("fiat", "USD", "1")])).await;
        Ok(world)
    }

    pub(super) async fn execute(&self, query: &str, input: Value) -> Result<(Value, Vec<ServerError>)> {
        let response = self
            .schema
            .execute(request(query, all_scopes()).variables(Variables::from_json(json!({"input": input}))))
            .await;
        Ok((response.data.into_json()?, response.errors))
    }

    pub(super) async fn link(&self, key_name: &str, private_key: &str) -> Result<(Value, Vec<ServerError>)> {
        self.execute(
            LINK,
            json!({
                "keyName": key_name,
                "privateKey": private_key,
                "ownerId": global_id(GlobalIdType::Owner, self.fixture.owner.id),
                "label": " \t",
            }),
        )
        .await
    }

    pub(super) async fn linked(&self, key_name: &str) -> Result<Value> {
        let (data, errors) = self.link(key_name, &private_pem()).await?;
        assert!(errors.is_empty(), "{errors:?}");
        Ok(data["linkCoinbase"]["connection"]["id"].clone())
    }

    pub(super) async fn update_key(
        &self,
        connection_id: &Value,
        key_name: &str,
        private_key: &str,
    ) -> Result<Vec<ServerError>> {
        let (_, errors) = self
            .execute(
                UPDATE_KEY,
                json!({"connectionId": connection_id, "keyName": key_name, "privateKey": private_key}),
            )
            .await?;
        Ok(errors)
    }

    pub(super) async fn stored_keys(&self) -> Result<Vec<StoredKey>> {
        Ok(sqlx::query_as(
            "SELECT key_name, private_key, sync_error, next_balance_sync_at IS NULL AS due
             FROM coinbase_connections ORDER BY id",
        )
        .fetch_all(&self.fixture.pool)
        .await?)
    }
}

pub(super) fn bad_input(errors: &[ServerError]) -> &str {
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(code(&errors[0]), "BAD_USER_INPUT");
    &errors[0].message
}

fn stored(key_name: &str, pem: &str) -> StoredKey {
    StoredKey {
        key_name: key_name.to_owned(),
        private_key: pem.trim().to_owned(),
        sync_error: None,
        due: true,
    }
}

#[tokio::test]
async fn links_replaces_the_key_and_unlinks_through_delete_connection() -> Result<()> {
    let world = World::accepting_keys().await?;
    let mut subscriber = world.resolver.coinbase.events.register_subscriber("test");
    let pem = private_pem();

    let (data, errors) = world.link(KEY_NAME, &pem.replace('\n', "\\n")).await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert!(!data.to_string().contains("PRIVATE KEY"));
    let linked = &data["linkCoinbase"];
    assert_eq!(
        linked["account"],
        json!({"name": DEFAULT_COINBASE_LABEL, "type": "CRYPTO_WALLET", "manual": false, "typeLocked": true})
    );
    assert_eq!(linked["connection"]["name"], DEFAULT_COINBASE_LABEL);
    assert_eq!(
        linked["connection"]["provider"],
        json!({"__typename": "CoinbaseConnection", "keyName": KEY_NAME, "lastSyncedAt": null, "syncError": null})
    );
    let connection_id = linked["connection"]["id"].clone();
    assert_eq!(world.stored_keys().await?, [stored(KEY_NAME, &pem)]);
    assert_eq!(
        subscriber.recv().await.unwrap().provider,
        SourceTable::CoinbaseConnections
    );

    let (data, errors) = world
        .fixture
        .execute("{ connections { items { id } } }", all_scopes())
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert!(
        data["connections"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["id"] == connection_id)
    );

    sqlx::query(
        "UPDATE coinbase_connections SET sync_error = 'expired', next_balance_sync_at = '2999-01-01T00:00:00Z'",
    )
    .execute(&world.fixture.pool)
    .await?;
    let rotated_pem = private_pem();
    let (data, errors) = world
        .execute(
            UPDATE_KEY,
            json!({"connectionId": connection_id, "keyName": ROTATED_KEY_NAME, "privateKey": rotated_pem}),
        )
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        data["updateCoinbaseKey"]["connection"],
        json!({"id": connection_id, "provider": {"keyName": ROTATED_KEY_NAME, "syncError": null}})
    );
    assert_eq!(world.stored_keys().await?, [stored(ROTATED_KEY_NAME, &rotated_pem)]);
    let resync = subscriber.recv().await.unwrap();
    assert_eq!(
        json!(global_id(GlobalIdType::Connection, resync.connection_id)),
        connection_id
    );

    let (data, errors) = world
        .execute(
            "mutation($input: UpdateConnectionInput!) { updateConnection(input: $input) { connection { isActive } } }",
            json!({"connectionId": connection_id, "isActive": false}),
        )
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(data["updateConnection"]["connection"]["isActive"], false);

    let (data, errors) = world
        .execute(
            "mutation($input: DeleteConnectionInput!) { deleteConnection(input: $input) { success } }",
            json!({"connectionId": connection_id}),
        )
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(data["deleteConnection"]["success"], true);
    assert!(world.stored_keys().await?.is_empty());
    let crypto_accounts = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM accounts a JOIN connections c ON c.id = a.connection_id WHERE c.source_table = 'coinbase_connections'",
    )
    .fetch_one(&world.fixture.pool)
    .await?;
    assert_eq!(crypto_accounts, 0);
    Ok(())
}
