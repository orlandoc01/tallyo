use anyhow::Result;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::json;

use super::{
    coinbase::{LINK, OTHER_ORG_KEY_NAME, ROTATED_KEY_NAME, World, bad_input},
    global_id,
};
use crate::{
    accounts::{coinbase::COINBASE_KEY_FOR_OTHER_ACCOUNT, store::COINBASE_ACCOUNT_ALREADY_LINKED},
    clients::coinbase::{ED25519_KEY_REJECTED, INVALID_KEY_NAME, INVALID_PRIVATE_KEY, KEY_REJECTED},
    ids::GlobalIdType,
    testutil::coinbase_mock::{
        self, KEY_NAME, OTHER_UUID_KEY_NAME, UUID_KEY_NAME, account, ed25519_secret, private_pem,
    },
};

#[tokio::test]
async fn one_connection_per_coinbase_account_and_keys_stay_with_their_account() -> Result<()> {
    let world = World::accepting_keys().await?;
    let first = world.linked(KEY_NAME).await?;
    let second = world.linked(OTHER_ORG_KEY_NAME).await?;
    let linked = world.stored_keys().await?;

    for same_account_key in [KEY_NAME, ROTATED_KEY_NAME] {
        let (_, errors) = world.link(same_account_key, &private_pem()).await?;
        assert_eq!(bad_input(&errors), COINBASE_ACCOUNT_ALREADY_LINKED);
    }

    let requests = world.server.received_requests().await.unwrap().len();
    for (connection_id, key_name) in [
        (&first, "organizations/org-9/apiKeys/key-1"),
        (&first, OTHER_ORG_KEY_NAME),
        (&second, KEY_NAME),
    ] {
        let errors = world.update_key(connection_id, key_name, &private_pem()).await?;
        assert_eq!(bad_input(&errors), COINBASE_KEY_FOR_OTHER_ACCOUNT);
    }
    assert_eq!(world.server.received_requests().await.unwrap().len(), requests);
    assert_eq!(world.stored_keys().await?, linked);
    Ok(())
}

async fn link_ids(world: &World) -> Result<Vec<String>> {
    Ok(
        sqlx::query_scalar("SELECT org_id FROM coinbase_connections ORDER BY id")
            .fetch_all(&world.fixture.pool)
            .await?,
    )
}

#[tokio::test]
async fn an_ed25519_key_links_once_under_its_own_key_id() -> Result<()> {
    let world = World::accepting_keys().await?;
    let secret = ed25519_secret();

    let (data, errors) = world.link(UUID_KEY_NAME, &secret).await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert!(!data.to_string().contains(&secret));
    assert_eq!(data["linkCoinbase"]["connection"]["provider"]["keyName"], UUID_KEY_NAME);
    assert_eq!(link_ids(&world).await?, [UUID_KEY_NAME]);
    let stored = world.stored_keys().await?;

    for same_key in [UUID_KEY_NAME.to_owned(), UUID_KEY_NAME.to_uppercase()] {
        let (_, errors) = world.link(&same_key, &secret).await?;
        assert_eq!(bad_input(&errors), COINBASE_ACCOUNT_ALREADY_LINKED);
    }
    assert_eq!(world.stored_keys().await?, stored);

    world.linked(OTHER_UUID_KEY_NAME).await?;
    world.linked(KEY_NAME).await?;
    assert_eq!(link_ids(&world).await?, [UUID_KEY_NAME, OTHER_UUID_KEY_NAME, "org-1"]);
    Ok(())
}

#[tokio::test]
async fn a_replacement_without_a_comparable_organization_moves_the_link_to_the_new_key() -> Result<()> {
    let world = World::accepting_keys().await?;
    let connection_id = world.linked(KEY_NAME).await?;

    for (key_name, private_key, link_id) in [
        (UUID_KEY_NAME, ed25519_secret(), UUID_KEY_NAME),
        (OTHER_UUID_KEY_NAME, ed25519_secret(), OTHER_UUID_KEY_NAME),
        (OTHER_ORG_KEY_NAME, private_pem(), "org-2"),
        (UUID_KEY_NAME, private_pem(), UUID_KEY_NAME),
    ] {
        let errors = world.update_key(&connection_id, key_name, &private_key).await?;
        assert!(errors.is_empty(), "{key_name}: {errors:?}");
        assert_eq!(link_ids(&world).await?, [link_id]);
    }
    Ok(())
}

#[tokio::test]
async fn a_replacement_cannot_take_the_key_or_organization_of_another_link() -> Result<()> {
    let world = World::accepting_keys().await?;
    let by_organization = world.linked(KEY_NAME).await?;
    let by_key_id = world.linked(UUID_KEY_NAME).await?;
    let linked = world.stored_keys().await?;

    for (connection_id, key_name) in [(&by_organization, UUID_KEY_NAME), (&by_key_id, ROTATED_KEY_NAME)] {
        let errors = world.update_key(connection_id, key_name, &private_pem()).await?;
        assert_eq!(bad_input(&errors), COINBASE_ACCOUNT_ALREADY_LINKED);
    }
    assert_eq!(world.stored_keys().await?, linked);
    assert_eq!(link_ids(&world).await?, ["org-1", UUID_KEY_NAME]);
    Ok(())
}

#[tokio::test]
async fn rejects_invalid_input_without_calling_coinbase() -> Result<()> {
    let world = World::new().await?;
    let pem = private_pem();
    let plaid_connection = json!(global_id(GlobalIdType::Connection, world.fixture.plaid_connection_id));
    for (key_name, private_key, message) in [
        ("key-1", pem.clone(), INVALID_KEY_NAME),
        ("00000000-0000-4000-8000-00000000000g", pem.clone(), INVALID_KEY_NAME),
        (KEY_NAME, STANDARD.encode([7; 48]), INVALID_PRIVATE_KEY),
        (KEY_NAME, "pem".to_owned(), INVALID_PRIVATE_KEY),
    ] {
        let (_, errors) = world.link(key_name, &private_key).await?;
        assert_eq!(bad_input(&errors), message);
        let errors = world.update_key(&plaid_connection, key_name, &private_key).await?;
        assert_eq!(bad_input(&errors), message);
    }

    let (_, errors) = world
        .execute(
            LINK,
            json!({"keyName": KEY_NAME, "privateKey": pem, "ownerId": global_id(GlobalIdType::Owner, 999)}),
        )
        .await?;
    assert_eq!(bad_input(&errors), "invalid owner id 999");

    let errors = world.update_key(&plaid_connection, KEY_NAME, &pem).await?;
    assert_eq!(
        bad_input(&errors),
        format!("coinbase connection {} not found", world.fixture.plaid_connection_id)
    );

    assert!(world.server.received_requests().await.unwrap().is_empty());
    assert!(world.stored_keys().await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn a_key_coinbase_rejects_is_neither_linked_nor_swapped_in() -> Result<()> {
    let world = World::new().await?;
    coinbase_mock::mount_rejected_key_once(&world.server).await;

    let (_, errors) = world.link(KEY_NAME, &private_pem()).await?;
    assert_eq!(bad_input(&errors), KEY_REJECTED);
    assert!(world.stored_keys().await?.is_empty());

    coinbase_mock::mount_accounts(&world.server, json!([account("fiat", "USD", "1")])).await;
    let connection_id = world.linked(KEY_NAME).await?;
    let linked = world.stored_keys().await?;

    world.server.reset().await;
    coinbase_mock::mount_rejected_key_once(&world.server).await;
    let errors = world
        .update_key(&connection_id, ROTATED_KEY_NAME, &private_pem())
        .await?;
    assert_eq!(bad_input(&errors), KEY_REJECTED);
    assert_eq!(world.stored_keys().await?, linked);
    Ok(())
}

#[tokio::test]
async fn a_rejected_ed25519_key_gets_the_algorithm_hint() -> Result<()> {
    let world = World::new().await?;
    coinbase_mock::mount_rejected_key_once(&world.server).await;

    let (_, errors) = world.link(UUID_KEY_NAME, &ed25519_secret()).await?;
    assert_eq!(bad_input(&errors), ED25519_KEY_REJECTED);
    assert!(world.stored_keys().await?.is_empty());

    coinbase_mock::mount_accounts(&world.server, json!([account("fiat", "USD", "1")])).await;
    let connection_id = world.linked(KEY_NAME).await?;
    let linked = world.stored_keys().await?;

    world.server.reset().await;
    coinbase_mock::mount_rejected_key_once(&world.server).await;
    let errors = world
        .update_key(&connection_id, UUID_KEY_NAME, &ed25519_secret())
        .await?;
    assert_eq!(bad_input(&errors), ED25519_KEY_REJECTED);
    assert_eq!(world.stored_keys().await?, linked);
    Ok(())
}

#[tokio::test]
async fn a_garbled_stored_key_name_does_not_block_its_replacement() -> Result<()> {
    let world = World::accepting_keys().await?;
    let connection_id = world.linked(KEY_NAME).await?;
    sqlx::query("UPDATE coinbase_connections SET key_name = 'garbled'")
        .execute(&world.fixture.pool)
        .await?;

    let errors = world
        .update_key(&connection_id, OTHER_ORG_KEY_NAME, &private_pem())
        .await?;

    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(link_ids(&world).await?, ["org-2"]);
    Ok(())
}

#[tokio::test]
async fn replacing_the_key_of_an_inactive_connection_waits_for_reactivation() -> Result<()> {
    let world = World::accepting_keys().await?;
    let mut subscriber = world.resolver.coinbase.events.register_subscriber("test");
    let connection_id = world.linked(KEY_NAME).await?;
    subscriber.recv().await.unwrap();
    sqlx::query("UPDATE connections SET is_active = 0")
        .execute(&world.fixture.pool)
        .await?;
    sqlx::query("UPDATE coinbase_connections SET next_balance_sync_at = '2999-01-01T00:00:00Z'")
        .execute(&world.fixture.pool)
        .await?;

    let errors = world
        .update_key(&connection_id, ROTATED_KEY_NAME, &private_pem())
        .await?;

    assert!(errors.is_empty(), "{errors:?}");
    assert!(subscriber.try_recv().is_err());
    assert!(world.stored_keys().await?[0].due);
    Ok(())
}
