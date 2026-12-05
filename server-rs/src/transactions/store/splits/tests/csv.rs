use super::*;

#[tokio::test]
async fn csv_export_lists_parts_and_import_updates_them() -> Result<()> {
    let world = world().await?;
    let parts = world.split(&[part(600, world.food), part(400, world.coffee)]).await?;
    let (exported, _) = export_transaction_page(&world.pool, None, None, 10).await?;
    let mut exported_parts = exported
        .iter()
        .map(|row| (row.transaction.id, row.source.as_str(), row.split_of.as_str()))
        .collect::<Vec<_>>();
    exported_parts.sort_unstable();
    assert_eq!(
        exported_parts,
        [
            (parts[0].id, "split", "old purchase"),
            (parts[1].id, "split", "old purchase")
        ]
    );
    let exported_part = exported
        .iter()
        .find(|row| row.transaction.id == parts[0].id)
        .expect("exported part");
    assert!(exported_part.external_id.starts_with("split-"));

    let row = ImportRow {
        row_num: 1,
        external_id: exported_part.external_id.clone(),
        source: "split".into(),
        account_id: "split-account".into(),
        datetime: ORIGINAL_AT.parse()?,
        posted_datetime: ORIGINAL_AT.parse()?,
        amount: Cents(600),
        merchant_name: "Shop".into(),
        original_name: String::new(),
        category: "Coffee".into(),
        notes: "note".into(),
        is_recurring: false,
        is_hidden: true,
        split_of: "old purchase".into(),
    };
    let result = import_transactions(
        &world.pool,
        &[
            row.clone(),
            ImportRow {
                row_num: 2,
                amount: Cents(700),
                ..row.clone()
            },
            ImportRow {
                row_num: 3,
                split_of: "new purchase".into(),
                ..row.clone()
            },
            ImportRow {
                row_num: 4,
                split_of: String::new(),
                ..row.clone()
            },
            ImportRow {
                row_num: 5,
                external_id: "new purchase".into(),
                source: "manual".into(),
                ..row.clone()
            },
        ],
    )
    .await?;
    assert_eq!((result.processed, result.skipped), (1, 4));
    assert_eq!(
        result
            .errors
            .iter()
            .map(|error| (error.row, error.message.as_str()))
            .collect::<Vec<_>>(),
        [
            (2, SPLIT_PART_AMOUNT_CHANGED),
            (3, SPLIT_PART_NOT_FOUND),
            (4, SPLIT_PART_NOT_FOUND),
            (5, SPLIT_PART_NOT_FOUND)
        ]
    );
    assert_eq!(world.listed_ids().await?, ids(&parts));
    let updated = transaction_by_id(&world.pool, parts[0].id).await?.expect("part");
    assert_eq!(
        (
            updated.amount,
            updated.merchant_name.as_deref(),
            updated.category.id,
            updated.notes.as_deref(),
            updated.is_hidden,
        ),
        (Cents(600), Some("Shop"), world.coffee, Some("note"), true)
    );

    for category in ["Uncategorized", "Missing"] {
        let kept_category = import_transactions(
            &world.pool,
            &[ImportRow {
                category: category.into(),
                ..row.clone()
            }],
        )
        .await?;
        assert_eq!(kept_category.processed, 1, "{category}");
        let part = transaction_by_id(&world.pool, parts[0].id).await?.expect("part");
        assert_eq!((part.category.id, part.is_reviewed), (world.coffee, true), "{category}");
    }

    let fresh = self::world().await?;
    let rejected = import_transactions(&fresh.pool, std::slice::from_ref(&row)).await?;
    assert_eq!((rejected.processed, rejected.skipped), (0, 1));
    assert_eq!(fresh.listed_ids().await?, [fresh.original]);

    let reimported = import_transactions(
        &world.pool,
        &[ImportRow {
            external_id: "old purchase".into(),
            source: "manual".into(),
            amount: Cents(1200),
            merchant_name: "old purchase".into(),
            category: "Food".into(),
            split_of: String::new(),
            ..row
        }],
    )
    .await?;
    assert_eq!(reimported.processed, 1);
    assert_eq!(
        world
            .parts()
            .await?
            .iter()
            .map(|part| (part.amount, part.is_split_remainder, part.is_reviewed))
            .collect::<Vec<_>>(),
        [
            (Cents(600), false, true),
            (Cents(400), false, true),
            (Cents(200), true, false)
        ]
    );

    let edited = world
        .split(&[
            kept(parts[1].id, 500, world.coffee),
            kept(world.parts().await?[2].id, 100, world.coffee),
            kept(parts[0].id, 600, world.food),
        ])
        .await?;
    assert_eq!(
        edited
            .iter()
            .map(|part| (part.amount, part.is_split_remainder, part.is_reviewed))
            .collect::<Vec<_>>(),
        [
            (Cents(500), false, true),
            (Cents(100), true, true),
            (Cents(600), false, true)
        ]
    );
    Ok(())
}
