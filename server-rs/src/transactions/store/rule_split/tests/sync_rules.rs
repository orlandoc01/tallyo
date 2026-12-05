use super::{
    sync::{AWAITING, Original, amounts, sync},
    *,
};
use crate::transactions::SyncedTransaction;

fn category_rule(world: &World, priority: i32) -> CreateRuleInput {
    CreateRuleInput {
        changes: TransactionUpdates {
            category_id: Some(gid(GlobalIdType::Category, world.coffee)),
            ..updates()
        },
        priority: Some(priority),
        split: None,
        ..rule_input(Vec::new())
    }
}

#[tokio::test]
async fn the_highest_priority_rule_wins_and_never_combines_with_another() -> Result<()> {
    let world = world().await?;
    let tag = create_tag(&world.pool, "Household", "#AABBCC").await?;
    create_rule(
        &world.pool,
        CreateRuleInput {
            priority: Some(1),
            ..rule_input(vec![percent(50.0, world.food), rest(world.food)])
        },
    )
    .await?;
    let (winner, _) = create_rule(
        &world.pool,
        CreateRuleInput {
            changes: TransactionUpdates {
                category_id: Some(gid(GlobalIdType::Category, world.coffee)),
                tag_ids: Some(vec![gid(GlobalIdType::Tag, tag.id)]),
                ..updates()
            },
            ..category_rule(&world, 2)
        },
    )
    .await?;
    let categorized = sync(&world, synced(1_000)).await?;
    assert_eq!(
        categorized,
        Original {
            is_reviewed: true,
            category_id: world.coffee,
            staged_for_llm: false,
            awaiting_split: false,
            ..AWAITING
        }
    );

    update_rule(
        &world.pool,
        rule_update(
            winner.id,
            TransactionUpdates {
                category_id: Some(gid(GlobalIdType::Category, world.coffee)),
                ..updates()
            },
            None,
        ),
    )
    .await?;
    let split = sync(
        &world,
        SyncedTransaction {
            external_id: "transaction-2".to_owned(),
            ..synced(1_000)
        },
    )
    .await?;
    assert!(split.is_split);
    let parts = world.parts(split.id).await?;
    assert!(parts.iter().all(|part| part.category.id == world.food));
    assert!(
        tags_by_transaction_ids(&world.pool, &[split.id, parts[0].id])
            .await?
            .is_empty()
    );
    Ok(())
}

#[tokio::test]
async fn the_amount_range_tests_the_originals_amount() -> Result<()> {
    let world = world().await?;
    create_rule(
        &world.pool,
        CreateRuleInput {
            amount_min: Some(Cents(-2_500)),
            amount_max: Some(Cents(-1_500)),
            ..rule_input(vec![
                fixed(-3_100, world.food),
                fixed(750, world.coffee),
                rest(world.coffee),
            ])
        },
    )
    .await?;
    let outside = sync(
        &world,
        SyncedTransaction {
            external_id: "transaction-2".to_owned(),
            ..synced(-9_000)
        },
    )
    .await?;
    assert!(!outside.is_split && !outside.awaiting_split);
    let inside = sync(&world, synced(-2_000)).await?;
    assert_eq!(
        amounts(&world, inside.id).await?,
        [Cents(-3_100), Cents(750), Cents(350)]
    );
    Ok(())
}

#[tokio::test]
async fn a_rule_made_split_behaves_like_one_made_by_hand() -> Result<()> {
    let world = world().await?;
    let rule = world.rule(vec![percent(30.0, world.food), rest(world.coffee)]).await?;
    let original = sync(&world, synced(1_000)).await?;
    let parts = world.parts(original.id).await?;

    assert_eq!(sync(&world, synced(1_000)).await?, original);
    assert_eq!(world.parts(original.id).await?, parts);

    sync(&world, synced(1_200)).await?;
    let grown = world.parts(original.id).await?;
    assert_eq!(
        grown
            .iter()
            .map(|part| (part.amount, part.is_split_remainder, part.is_reviewed, part.category.id))
            .collect::<Vec<_>>(),
        [
            (Cents(300), false, true, world.food),
            (Cents(700), false, true, world.coffee),
            (Cents(200), true, false, 0),
        ]
    );
    sync(&world, synced(1_000)).await?;
    assert_eq!(amounts(&world, original.id).await?, [Cents(300), Cents(700)]);

    assert!(delete_rule(&world.pool, rule.id).await?);
    assert_eq!(world.parts(original.id).await?.len(), 2);
    Ok(())
}

#[tokio::test]
async fn a_reviewed_transaction_is_left_alone() -> Result<()> {
    let world = world().await?;
    create_rule(&world.pool, category_rule(&world, 0)).await?;
    let reviewed = sync(&world, synced(1_000)).await?;
    assert!(reviewed.is_reviewed);
    create_rule(
        &world.pool,
        CreateRuleInput {
            priority: Some(5),
            ..rule_input(vec![percent(50.0, world.food), rest(world.food)])
        },
    )
    .await?;
    assert_eq!(sync(&world, synced(1_000)).await?, reviewed);
    assert!(world.parts(reviewed.id).await?.is_empty());
    Ok(())
}
