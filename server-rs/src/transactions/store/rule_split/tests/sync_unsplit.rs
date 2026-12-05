use super::sync::Original;
use super::{
    sync::{AWAITING, SPLIT, StoredFlags, amounts, stored_flags, sync},
    *,
};
use crate::transactions::SyncedTransaction;

#[tokio::test]
async fn fewer_than_two_non_zero_parts_leave_the_match_unsplit_and_unreviewed() -> Result<()> {
    let world = world().await?;
    let tag = create_tag(&world.pool, "Household", "#AABBCC").await?;
    create_rule(
        &world.pool,
        CreateRuleInput {
            changes: TransactionUpdates {
                merchant_name: Some("Grocer".into()),
                tag_ids: Some(vec![gid(GlobalIdType::Tag, tag.id)]),
                ..updates()
            },
            ..rule_input(vec![fixed(1_000, world.food), rest(world.coffee)])
        },
    )
    .await?;
    let original = sync(&world, synced(1_000)).await?;
    assert_eq!(original, AWAITING);
    assert!(world.parts(original.id).await?.is_empty());
    assert_eq!(
        stored_flags(&world, original.id).await?,
        StoredFlags {
            merchant_name: Some("Grocer".to_owned()),
            is_hidden: false,
            is_recurring: false,
            pending: false,
        }
    );
    assert_eq!(
        tags_by_transaction_ids(&world.pool, &[original.id]).await?[&original.id][0].id,
        tag.id
    );

    assert_eq!(sync(&world, synced(1_500)).await?, SPLIT);
    assert_eq!(amounts(&world, original.id).await?, [Cents(1_000), Cents(500)]);
    Ok(())
}

#[tokio::test]
async fn a_pending_match_is_split_only_once_it_posts() -> Result<()> {
    let world = world().await?;
    create_rule(
        &world.pool,
        CreateRuleInput {
            changes: TransactionUpdates {
                merchant_name: Some("Grocer".into()),
                is_hidden: Some(true),
                ..updates()
            },
            ..rule_input(vec![percent(50.0, world.food), rest(world.coffee)])
        },
    )
    .await?;
    let pending = SyncedTransaction {
        pending: true,
        ..synced(1_000)
    };
    let original = sync(&world, pending.clone()).await?;
    assert_eq!(original, AWAITING);
    assert_eq!(
        stored_flags(&world, original.id).await?,
        StoredFlags {
            merchant_name: Some("Grocer".to_owned()),
            is_hidden: true,
            is_recurring: false,
            pending: true,
        }
    );
    assert_eq!(sync(&world, pending).await?, AWAITING);

    assert_eq!(sync(&world, synced(1_000)).await?, SPLIT);
    let parts = world.parts(original.id).await?;
    assert_eq!(amounts(&world, original.id).await?, [Cents(500), Cents(500)]);
    assert!(parts.iter().all(|part| part.is_hidden && !part.pending));
    Ok(())
}

#[tokio::test]
async fn a_pending_match_reviewed_before_it_posts_is_left_alone() -> Result<()> {
    let world = world().await?;
    world.rule(vec![percent(50.0, world.food), rest(world.coffee)]).await?;
    let original = sync(
        &world,
        SyncedTransaction {
            pending: true,
            ..synced(1_000)
        },
    )
    .await?;
    update_transaction(
        &world.pool,
        original.id,
        &TransactionUpdates {
            category_id: Some(gid(GlobalIdType::Category, world.coffee)),
            ..updates()
        },
    )
    .await?;
    let posted = sync(&world, synced(1_000)).await?;
    assert_eq!(
        (posted.is_split, posted.is_reviewed, posted.category_id),
        (false, true, world.coffee)
    );
    assert!(world.parts(original.id).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn a_pending_match_that_posts_under_a_new_id_is_split() -> Result<()> {
    let world = world().await?;
    world.rule(vec![percent(50.0, world.food), rest(world.coffee)]).await?;
    let pending = sync(
        &world,
        SyncedTransaction {
            external_id: "pending".to_owned(),
            pending: true,
            ..synced(1_000)
        },
    )
    .await?;
    assert_eq!(pending, AWAITING);
    let posted = sync(&world, synced(1_000)).await?;
    assert_eq!(posted, Original { id: 2, ..SPLIT });
    assert_eq!(amounts(&world, posted.id).await?, [Cents(500), Cents(500)]);
    assert!(world.parts(pending.id).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn a_row_older_than_its_rule_takes_the_rules_hide_and_recurring_when_split() -> Result<()> {
    let world = world().await?;
    let original = sync(&world, synced(1_000)).await?;
    create_rule(
        &world.pool,
        CreateRuleInput {
            changes: TransactionUpdates {
                is_hidden: Some(true),
                is_recurring: Some(true),
                ..updates()
            },
            ..rule_input(vec![percent(50.0, world.food), rest(world.coffee)])
        },
    )
    .await?;
    assert_eq!(sync(&world, synced(1_000)).await?, SPLIT);
    let flags = stored_flags(&world, original.id).await?;
    assert!(flags.is_hidden && flags.is_recurring);
    let parts = world.parts(original.id).await?;
    assert_eq!(parts.len(), 2);
    assert!(parts.iter().all(|part| part.is_hidden && part.is_recurring));
    Ok(())
}

#[tokio::test]
async fn a_rule_that_says_not_hidden_and_not_recurring_hides_nothing_and_clears_recurring() -> Result<()> {
    let world = world().await?;
    let original = sync(&world, synced(1_000)).await?;
    sqlx::query("UPDATE transactions SET is_recurring = 1 WHERE id = ?")
        .bind(original.id)
        .execute(&world.pool)
        .await?;
    create_rule(
        &world.pool,
        CreateRuleInput {
            changes: TransactionUpdates {
                is_hidden: Some(false),
                is_recurring: Some(false),
                ..updates()
            },
            ..rule_input(vec![percent(50.0, world.food), rest(world.coffee)])
        },
    )
    .await?;
    assert_eq!(sync(&world, synced(1_000)).await?, SPLIT);
    let flags = stored_flags(&world, original.id).await?;
    assert!(!flags.is_hidden && !flags.is_recurring);
    let parts = world.parts(original.id).await?;
    assert_eq!(parts.len(), 2);
    assert!(parts.iter().all(|part| !part.is_hidden && !part.is_recurring));
    Ok(())
}
