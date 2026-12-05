use super::{
    sync::{amounts, sync, synced, synced_split},
    *,
};
use crate::transactions::SyncedTransaction;

#[tokio::test]
async fn an_amount_change_adds_adjusts_and_removes_one_remainder_line() -> Result<()> {
    let world = synced_split().await?;
    sync(
        &world,
        SyncedTransaction {
            merchant_name: Some("Grocer".to_owned()),
            ..synced(1500)
        },
    )
    .await?;
    let parts = world.parts().await?;
    assert_eq!(amounts(&world).await?, [Cents(1000), Cents(234), Cents(266)]);
    let remainder = &parts[2];
    assert_eq!(
        (
            remainder.is_split_remainder,
            remainder.is_reviewed,
            remainder.category.id,
            remainder.merchant_name.as_deref(),
            remainder.datetime,
        ),
        (true, false, 0, Some("Grocer"), parts[0].datetime)
    );
    assert!(
        parts[..2]
            .iter()
            .all(|part| !part.is_split_remainder && part.is_reviewed)
    );

    sync(&world, synced(1300)).await?;
    let adjusted = world.parts().await?;
    assert_eq!(
        (adjusted.len(), adjusted[2].id, adjusted[2].amount),
        (3, remainder.id, Cents(66))
    );

    sync(&world, synced(1234)).await?;
    assert_eq!(amounts(&world).await?, [Cents(1000), Cents(234)]);
    Ok(())
}

#[tokio::test]
async fn a_categorized_remainder_line_is_unreviewed_again_only_when_its_amount_changes() -> Result<()> {
    let world = synced_split().await?;
    sync(&world, synced(1500)).await?;
    let remainder_id = world.parts().await?[2].id;
    update_transaction(
        &world.pool,
        remainder_id,
        &TransactionUpdates {
            category_id: Some(gid(GlobalIdType::Category, world.coffee)),
            ..updates()
        },
    )
    .await?;
    sync(&world, synced(1500)).await?;
    assert!(world.stored(remainder_id).await?.is_reviewed);

    sync(&world, synced(1400)).await?;
    let remainder = world.stored(remainder_id).await?;
    assert_eq!(
        (
            remainder.amount,
            remainder.is_reviewed,
            remainder.is_split_remainder,
            remainder.category.id
        ),
        (Cents(166), false, true, world.coffee)
    );
    Ok(())
}

#[tokio::test]
async fn a_resized_remainder_line_follows_later_changes_even_below_the_allocated_sum() -> Result<()> {
    let world = synced_split().await?;
    sync(&world, synced(1500)).await?;
    let parts = world.parts().await?;
    world
        .split(&[
            kept(parts[0].id, 1000, world.food),
            kept(parts[1].id, 400, world.food),
            kept(parts[2].id, 100, world.coffee),
        ])
        .await?;

    sync(&world, synced(1600)).await?;
    let remainder = world.stored(parts[2].id).await?;
    assert_eq!((remainder.amount, remainder.is_reviewed), (Cents(200), false));
    sync(&world, synced(1200)).await?;
    assert_eq!(amounts(&world).await?, [Cents(1000), Cents(400), Cents(-200)]);
    Ok(())
}
