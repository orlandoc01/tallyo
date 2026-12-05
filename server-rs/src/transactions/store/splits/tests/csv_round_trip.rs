use super::*;

#[tokio::test]
async fn csv_reimport_keeps_a_split_originals_stored_state() -> Result<()> {
    let world = world().await?;
    let tag = create_tag(&world.pool, "Morning", "#AABBCC").await?;
    world.split(&[part(600, world.coffee), part(400, world.coffee)]).await?;
    create_rule(
        &world.pool,
        CreateRuleInput {
            merchant_pattern: Some("shop".into()),
            original_pattern: None,
            changes: TransactionUpdates {
                is_recurring: Some(true),
                is_hidden: Some(true),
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
    let before = transaction_by_id(&world.pool, world.original).await?.expect("original");

    let result = import_transactions(
        &world.pool,
        &[ImportRow {
            row_num: 1,
            external_id: "old purchase".into(),
            source: "manual".into(),
            account_id: "split-account".into(),
            datetime: ORIGINAL_AT.parse()?,
            posted_datetime: ORIGINAL_AT.parse()?,
            amount: Cents(1000),
            merchant_name: "Shop".into(),
            original_name: String::new(),
            category: String::new(),
            notes: "note".into(),
            is_recurring: false,
            is_hidden: false,
            split_of: String::new(),
        }],
    )
    .await?;
    assert_eq!(result.processed, 1);
    let after = transaction_by_id(&world.pool, world.original).await?.expect("original");
    assert_eq!(
        (
            after.category.id,
            after.is_reviewed,
            after.is_recurring,
            after.is_hidden,
            after.notes,
            after.merchant_name,
        ),
        (
            world.food,
            before.is_reviewed,
            false,
            false,
            None,
            Some("old purchase".to_owned())
        )
    );
    assert!(
        tags_by_transaction_ids(&world.pool, &[world.original])
            .await?
            .is_empty()
    );
    assert_eq!(world.tag_count(tag.id).await?, 0);
    assert_eq!(
        unsplit_transaction(&world.pool, world.original).await?.category.id,
        world.food
    );
    Ok(())
}

fn original_row(amount: i64) -> ImportRow {
    ImportRow {
        row_num: 1,
        external_id: "old purchase".into(),
        source: "manual".into(),
        account_id: "split-account".into(),
        datetime: ORIGINAL_AT.parse().expect("valid datetime"),
        posted_datetime: ORIGINAL_AT.parse().expect("valid datetime"),
        amount: Cents(amount),
        merchant_name: "old purchase".into(),
        original_name: String::new(),
        category: String::new(),
        notes: String::new(),
        is_recurring: false,
        is_hidden: false,
        split_of: String::new(),
    }
}

#[tokio::test]
async fn a_csv_round_trip_leaves_a_split_unchanged() -> Result<()> {
    let world = world().await?;
    world.split(&[part(600, world.food), part(400, world.coffee)]).await?;
    import_transactions(&world.pool, &[original_row(1200)]).await?;
    let remainder_id = world.parts().await?[2].id;
    update_transaction(
        &world.pool,
        remainder_id,
        &TransactionUpdates {
            category_id: Some(gid(GlobalIdType::Category, world.food)),
            ..updates()
        },
    )
    .await?;
    import_transactions(&world.pool, &[original_row(1300)]).await?;
    let state = async || -> Result<Vec<_>> {
        Ok(world
            .parts()
            .await?
            .into_iter()
            .map(|part| {
                (
                    part.id,
                    part.amount,
                    part.category.id,
                    part.is_reviewed,
                    part.is_split_remainder,
                    part.is_hidden,
                    part.is_recurring,
                    part.merchant_name,
                    part.notes,
                )
            })
            .collect())
    };
    let before = state().await?;
    assert_eq!(
        (before[2].1, before[2].2, before[2].3, before[2].4),
        (Cents(300), world.food, false, true)
    );

    let (exported, _) = export_transaction_page(&world.pool, None, None, 10).await?;
    let mut writer = ::csv::Writer::from_writer(Vec::new());
    writer.write_record(crate::transactions::EXPORT_CSV_HEADER)?;
    exported
        .iter()
        .try_for_each(|row| writer.write_record(crate::transactions::export_row(row)))?;
    let text = String::from_utf8(writer.into_inner()?)?;
    assert!(text.lines().next().is_some_and(|header| header.ends_with(",split_of")));
    assert_eq!(text.lines().filter(|line| line.ends_with(",old purchase")).count(), 3);

    let (rows, errors) = crate::transactions::parse_import_csv(text.as_bytes())?;
    assert!(errors.is_empty(), "{errors:?}");
    assert!(
        rows.iter()
            .all(|row| row.split_of == "old purchase" && row.source == "split")
    );
    let result = import_transactions(&world.pool, &rows).await?;
    assert_eq!((result.processed, result.skipped), (3, 0));
    assert_eq!(state().await?, before);
    Ok(())
}
