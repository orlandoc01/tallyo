use chrono::NaiveDate;

use super::{
    super::super::{
        plaid_sync::plaid_transaction_ids_in_window,
        sync::{delete_synced_transaction, upsert_synced_transaction},
    },
    *,
};
use crate::transactions::{SyncedTransaction, TransactionSource};

pub(super) use crate::testutil::transactions::synced;

pub(super) async fn sync(world: &World, transaction: SyncedTransaction) -> Result<bool> {
    let mut connection = world.pool.acquire().await?;
    upsert_synced_transaction(&mut connection, &transaction).await
}

// A provider transaction of 1234 split by hand into 1000 and 234.
pub(super) async fn synced_split() -> Result<World> {
    let pool = crate::database::dbtest::open().await?;
    let account_id = account(&pool, "split-account").await?;
    let food = category(&pool, "Food", CategoryKind::Expense).await?.id;
    let coffee = category(&pool, "Coffee", CategoryKind::Expense).await?.id;
    let mut world = World {
        pool,
        account_id,
        food,
        coffee,
        original: 0,
    };
    assert!(sync(&world, synced(1234)).await?);
    world.original = sqlx::query_scalar("SELECT id FROM transactions")
        .fetch_one(&world.pool)
        .await?;
    world.split(&[part(1000, world.food), part(234, world.food)]).await?;
    Ok(world)
}

pub(super) async fn amounts(world: &World) -> Result<Vec<Cents>> {
    Ok(world.parts().await?.iter().map(|part| part.amount).collect())
}

#[derive(Debug, PartialEq, sqlx::FromRow)]
struct Categorization {
    category_id: i64,
    is_reviewed: bool,
    staged_for_llm: bool,
    pfc2_categorized: bool,
}

async fn categorization(world: &World) -> Result<Categorization> {
    sqlx::query_as("SELECT category_id, is_reviewed, staged_for_llm, pfc2_categorized FROM transactions WHERE id = ?")
        .bind(world.original)
        .fetch_one(&world.pool)
        .await
        .map_err(Into::into)
}

const UNTOUCHED: Categorization = Categorization {
    category_id: 0,
    is_reviewed: false,
    staged_for_llm: false,
    pfc2_categorized: false,
};

#[tokio::test]
async fn a_resync_applies_no_rule_to_an_unreviewed_split_original() -> Result<()> {
    let world = synced_split().await?;
    let tag = create_tag(&world.pool, "Morning", "#AABBCC").await?;
    create_rule(
        &world.pool,
        CreateRuleInput {
            merchant_pattern: Some("grocery".into()),
            original_pattern: None,
            changes: TransactionUpdates {
                category_id: Some(gid(GlobalIdType::Category, world.coffee)),
                tag_ids: Some(vec![gid(GlobalIdType::Tag, tag.id)]),
                ..updates()
            },
            account_ids: None,
            amount_min: None,
            amount_max: None,
            priority: None,
            apply_retroactively: None,
            split: None,
        },
    )
    .await?;
    assert!(!sync(&world, synced(1234)).await?);
    assert_eq!(categorization(&world).await?, UNTOUCHED);
    assert!(
        tags_by_transaction_ids(&world.pool, &[world.original])
            .await?
            .is_empty()
    );
    assert_eq!(amounts(&world).await?, [Cents(1000), Cents(234)]);
    Ok(())
}

#[tokio::test]
async fn the_upsert_keeps_a_split_originals_categorization_columns() -> Result<()> {
    let world = synced_split().await?;
    queries::upsert_synced_transaction(
        &world.pool,
        queries::UpsertSyncedTransactionParams {
            external_id: "transaction",
            account_id: world.account_id,
            amount_cents: Cents(1234),
            datetime: "2026-09-06T12:00:00Z".parse::<chrono::DateTime<chrono::Utc>>()?.into(),
            posted_datetime: "2026-09-06T12:00:00Z".parse::<chrono::DateTime<chrono::Utc>>()?.into(),
            merchant_name: Some("Grocery"),
            original_name: Some("Grocery"),
            logo_url: None,
            category_id: world.coffee,
            is_reviewed: true,
            plaid_category: None,
            raw_provider_json: None,
            source: "plaid",
            pending: false,
            is_recurring: false,
            is_hidden: false,
            staged_for_llm: true,
            pfc_2_categorized: true,
            awaiting_split: false,
        },
    )
    .await?;
    assert_eq!(categorization(&world).await?, UNTOUCHED);
    Ok(())
}

#[tokio::test]
async fn date_account_and_description_changes_reach_the_parts_but_a_merchant_rename_does_not() -> Result<()> {
    let world = synced_split().await?;
    let moved_account_id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO accounts (external_id, owner_id, name, type) SELECT 'account-2', owner_id, name, type FROM accounts WHERE id = ? RETURNING id",
    )
    .bind(world.account_id)
    .fetch_one(&world.pool)
    .await?;
    sync(
        &world,
        SyncedTransaction {
            account_id: "account-2".to_owned(),
            datetime: "2026-09-07T12:00:00Z".parse()?,
            posted_datetime: "2026-09-08T12:00:00Z".parse()?,
            merchant_name: Some("Grocer".to_owned()),
            original_name: Some("Grocery Store".to_owned()),
            ..synced(1234)
        },
    )
    .await?;
    assert_eq!(
        world.stored(world.original).await?.merchant_name.as_deref(),
        Some("Grocer")
    );
    let parts = world.parts().await?;
    assert_eq!(parts.len(), 2);
    for part in parts {
        assert_eq!(
            (
                part.account.id,
                part.datetime.to_rfc3339(),
                part.posted_datetime.to_rfc3339(),
                part.original_name.as_deref(),
                part.merchant_name.as_deref(),
            ),
            (
                moved_account_id,
                "2026-09-07T12:00:00+00:00".to_owned(),
                "2026-09-08T12:00:00+00:00".to_owned(),
                Some("Grocery Store"),
                Some("Grocery"),
            )
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_provider_removal_deletes_the_original_with_its_parts() -> Result<()> {
    let world = synced_split().await?;
    sync(&world, synced(1500)).await?;
    assert_eq!(
        plaid_transaction_ids_in_window(
            &world.pool,
            &["split-account".to_owned()],
            NaiveDate::from_ymd_opt(2026, 9, 1).expect("valid date"),
            NaiveDate::from_ymd_opt(2026, 9, 30).expect("valid date"),
        )
        .await?,
        ["transaction"]
    );
    let mut connection = world.pool.acquire().await?;
    delete_synced_transaction(&mut connection, TransactionSource::Plaid, "transaction").await?;
    drop(connection);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM transactions")
            .fetch_one(&world.pool)
            .await?,
        0
    );
    Ok(())
}
