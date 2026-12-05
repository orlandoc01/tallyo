use super::*;

#[tokio::test]
async fn overlapping_splits_leave_parts_that_sum_to_the_original() -> Result<()> {
    let world = world().await?;
    let parts = [part(600, world.food), part(400, world.coffee)];
    let (first, second) = tokio::join!(
        split_transaction(&world.pool, world.original, &parts),
        split_transaction(&world.pool, world.original, &parts),
    );
    first?;
    second?;
    assert_eq!(
        world.parts().await?.iter().map(|part| part.amount).collect::<Vec<_>>(),
        [Cents(600), Cents(400)]
    );
    Ok(())
}

fn changes(world: &World) -> TransactionUpdates {
    TransactionUpdates {
        notes: Some("note".into()),
        is_hidden: Some(true),
        category_id: Some(gid(GlobalIdType::Category, world.coffee)),
        ..updates()
    }
}

// Either the update lost and changed nothing, or it ran first and the parts were made from its result.
async fn assert_update_did_not_land_on_a_split_original(world: &World, update_error: Option<String>) -> Result<()> {
    let original = world.stored(world.original).await?;
    let parts = world.parts().await?;
    assert_eq!(parts.iter().map(|part| part.amount).sum::<Cents>(), Cents(1000));
    match update_error {
        Some(message) => {
            assert_eq!(message, EDIT_SPLIT_ORIGINAL);
            assert_eq!(
                (original.category.id, original.notes, original.is_hidden),
                (world.food, None, false)
            );
        }
        None => assert!(parts.iter().all(|part| part.is_hidden)),
    }
    Ok(())
}

#[tokio::test]
async fn an_update_racing_a_split_never_rewrites_a_split_original() -> Result<()> {
    let world = world().await?;
    let parts = [part(600, world.food), part(400, world.coffee)];
    let changes = changes(&world);
    let (updated, split) = tokio::join!(
        update_transaction(&world.pool, world.original, &changes),
        split_transaction(&world.pool, world.original, &parts),
    );
    split?;
    assert_update_did_not_land_on_a_split_original(&world, updated.err().map(|error| error.to_string())).await
}

#[tokio::test]
async fn a_bulk_update_racing_a_split_never_rewrites_a_split_original() -> Result<()> {
    let world = world().await?;
    let parts = [part(600, world.food), part(400, world.coffee)];
    let changes = changes(&world);
    let targets = global_ids(&[world.original]);
    let (updated, split) = tokio::join!(
        bulk_update_transactions(&world.pool, Some(&targets), None, Some(&changes)),
        split_transaction(&world.pool, world.original, &parts),
    );
    split?;
    let skipped = updated?.is_empty();
    assert_update_did_not_land_on_a_split_original(&world, skipped.then(|| EDIT_SPLIT_ORIGINAL.to_owned())).await
}

#[tokio::test]
async fn a_delete_racing_a_split_never_removes_a_part_that_reused_its_id() -> Result<()> {
    for bulk in [false, true] {
        let world = world().await?;
        let freed = world.other().await?;
        assert!(delete_transaction(&world.pool, freed).await?);
        let parts = [part(600, world.food), part(400, world.coffee)];
        let targets = global_ids(&[freed]);
        let split = if bulk {
            let (deleted, split) = tokio::join!(
                bulk_delete_transactions(&world.pool, Some(&targets), None),
                split_transaction(&world.pool, world.original, &parts),
            );
            assert_eq!(deleted?, 0);
            split
        } else {
            let (deleted, split) = tokio::join!(
                delete_transaction(&world.pool, freed),
                split_transaction(&world.pool, world.original, &parts),
            );
            assert!(!deleted?);
            split
        };
        split?;
        let stored = world.parts().await?;
        assert!(ids(&stored).contains(&freed), "the first part reuses the freed id");
        assert_eq!(
            stored.iter().map(|part| part.amount).collect::<Vec<_>>(),
            [Cents(600), Cents(400)],
            "bulk = {bulk}"
        );
    }
    Ok(())
}
