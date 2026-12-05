use super::{
    super::super::llm_store,
    sync::{AWAITING, Original, amounts, sync},
    *,
};
use crate::transactions::SyncedTransaction;

async fn flag(world: &World, column: &str, id: i64) -> Result<bool> {
    sqlx::query_scalar(&format!("SELECT {column} FROM transactions WHERE id = ?"))
        .bind(id)
        .fetch_one(&world.pool)
        .await
        .map_err(Into::into)
}

#[tokio::test]
async fn fixed_amounts_that_overflow_leave_the_match_unsplit_and_the_sync_intact() -> Result<()> {
    const HUGE: i64 = 9_000_000_000_000_000_000;
    let world = world().await?;
    world
        .rule(vec![
            fixed(HUGE, world.food),
            fixed(HUGE, world.food),
            fixed(-HUGE, world.coffee),
            fixed(-HUGE, world.coffee),
            rest(world.coffee),
        ])
        .await?;
    let original = sync(&world, synced(1_000)).await?;
    assert_eq!(original, AWAITING);
    assert!(world.parts(original.id).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn a_split_made_by_hand_is_never_replaced_by_the_template() -> Result<()> {
    let world = world().await?;
    let original = sync(&world, synced(1_000)).await?;
    split_transaction(
        &world.pool,
        original.id,
        &[part(600, world.food), part(400, world.coffee)],
    )
    .await?;
    world.rule(vec![percent(50.0, world.food), rest(world.coffee)]).await?;
    let resynced = sync(&world, synced(1_000)).await?;
    assert!(resynced.is_split && !resynced.is_reviewed);
    assert_eq!(amounts(&world, original.id).await?, [Cents(600), Cents(400)]);
    Ok(())
}

#[tokio::test]
async fn an_unsplit_rule_made_split_is_never_split_by_a_rule_again() -> Result<()> {
    let world = world().await?;
    world.rule(vec![percent(50.0, world.food), rest(world.coffee)]).await?;
    let original = sync(&world, synced(1_000)).await?;
    assert!(original.is_split);
    let restored = unsplit_transaction(&world.pool, original.id).await?;
    assert!(!restored.is_reviewed);

    let resynced = sync(&world, synced(1_000)).await?;
    assert_eq!(resynced, AWAITING);
    assert!(world.parts(original.id).await?.is_empty());

    split_transaction(
        &world.pool,
        original.id,
        &[part(700, world.food), part(300, world.coffee)],
    )
    .await?;
    assert_eq!(amounts(&world, original.id).await?, [Cents(700), Cents(300)]);
    assert!(sync(&world, synced(1_000)).await?.is_split);
    assert_eq!(amounts(&world, original.id).await?, [Cents(700), Cents(300)]);
    Ok(())
}

#[tokio::test]
async fn an_unsplit_hand_made_split_is_not_split_by_a_matching_rule() -> Result<()> {
    let world = world().await?;
    let original = sync(&world, synced(1_000)).await?;
    split_transaction(
        &world.pool,
        original.id,
        &[part(600, world.food), part(400, world.coffee)],
    )
    .await?;
    unsplit_transaction(&world.pool, original.id).await?;
    world.rule(vec![percent(50.0, world.food), rest(world.coffee)]).await?;
    let resynced = sync(&world, synced(1_000)).await?;
    assert!(!resynced.is_split && !resynced.is_reviewed && resynced.awaiting_split);
    assert!(world.parts(original.id).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn the_llm_leaves_an_unsplit_transaction_unreviewed_before_any_resync() -> Result<()> {
    let world = world().await?;
    let original = sync(&world, synced(1_000)).await?;
    split_transaction(
        &world.pool,
        original.id,
        &[part(600, world.food), part(400, world.coffee)],
    )
    .await?;
    unsplit_transaction(&world.pool, original.id).await?;
    llm_store::apply_category(&world.pool, original.id, world.coffee).await?;
    let restored = transaction_by_id(&world.pool, original.id).await?.expect("original");
    assert_eq!((restored.category.id, restored.is_reviewed), (world.coffee, false));
    Ok(())
}

#[tokio::test]
async fn the_llm_never_unreviews_an_unsplit_transaction_the_user_marked_uncategorized() -> Result<()> {
    let world = world().await?;
    let original = sync(&world, synced(1_000)).await?;
    split_transaction(
        &world.pool,
        original.id,
        &[part(600, world.food), part(400, world.coffee)],
    )
    .await?;
    unsplit_transaction(&world.pool, original.id).await?;
    update_transaction(
        &world.pool,
        original.id,
        &TransactionUpdates {
            category_id: Some(gid(GlobalIdType::Category, 0)),
            ..updates()
        },
    )
    .await?;
    llm_store::apply_category(&world.pool, original.id, world.coffee).await?;
    assert!(flag(&world, "is_reviewed", original.id).await?);
    Ok(())
}

#[tokio::test]
async fn a_waiting_match_that_stops_matching_stops_waiting() -> Result<()> {
    let world = world().await?;
    let rule = world.rule(vec![fixed(1_000, world.food), rest(world.coffee)]).await?;
    assert_eq!(sync(&world, synced(1_000)).await?, AWAITING);
    assert!(delete_rule(&world.pool, rule.id).await?);
    assert_eq!(
        sync(&world, synced(1_000)).await?,
        Original {
            awaiting_split: false,
            ..AWAITING
        }
    );
    Ok(())
}

#[tokio::test]
async fn categorizing_or_splitting_a_waiting_match_clears_its_flag() -> Result<()> {
    let world = world().await?;
    world.rule(vec![fixed(1_000, world.food), rest(world.coffee)]).await?;
    let categorized = sync(&world, synced(1_000)).await?;
    let split = sync(
        &world,
        SyncedTransaction {
            external_id: "transaction-2".to_owned(),
            ..synced(1_000)
        },
    )
    .await?;
    assert!(categorized.awaiting_split && split.awaiting_split);

    update_transaction(
        &world.pool,
        categorized.id,
        &TransactionUpdates {
            category_id: Some(gid(GlobalIdType::Category, world.coffee)),
            ..updates()
        },
    )
    .await?;
    assert!(!flag(&world, "awaiting_split", categorized.id).await?);

    split_transaction(&world.pool, split.id, &[part(600, world.food), part(400, world.coffee)]).await?;
    assert!(!flag(&world, "awaiting_split", split.id).await?);
    Ok(())
}
