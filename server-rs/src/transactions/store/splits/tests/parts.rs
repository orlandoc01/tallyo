use super::*;

#[tokio::test]
async fn new_parts_inherit_hidden_but_not_notes() -> Result<()> {
    let world = world().await?;
    update_transaction(
        &world.pool,
        world.original,
        &TransactionUpdates {
            notes: Some("note".into()),
            is_hidden: Some(true),
            ..updates()
        },
    )
    .await?;
    let parts = world
        .split(&[
            part(600, world.food),
            SplitPartInput {
                is_hidden: Some(false),
                ..part(400, world.coffee)
            },
        ])
        .await?;
    assert_eq!(
        parts
            .iter()
            .map(|part| (part.is_hidden, part.notes.as_deref()))
            .collect::<Vec<_>>(),
        [(true, None), (false, None)]
    );
    Ok(())
}

#[tokio::test]
async fn a_kept_part_keeps_the_fields_its_input_leaves_out() -> Result<()> {
    let world = world().await?;
    let parts = world
        .split(&[
            SplitPartInput {
                notes: Some("note".into()),
                is_hidden: Some(true),
                ..part(600, world.food)
            },
            part(400, world.coffee),
        ])
        .await?;
    let edited = world
        .split(&[kept(parts[0].id, 700, world.food), kept(parts[1].id, 300, world.coffee)])
        .await?;
    assert_eq!(
        (edited[0].amount, edited[0].notes.as_deref(), edited[0].is_hidden),
        (Cents(700), Some("note"), true)
    );
    assert_eq!((edited[1].notes.as_deref(), edited[1].is_hidden), (None, false));
    Ok(())
}
