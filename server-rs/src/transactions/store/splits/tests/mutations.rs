use super::*;

#[tokio::test]
async fn splits_edits_and_unsplits_a_transaction() -> Result<()> {
    let world = world().await?;
    let tag = create_tag(&world.pool, "Morning", "#AABBCC").await?;
    update_transaction(
        &world.pool,
        world.original,
        &TransactionUpdates {
            is_recurring: Some(true),
            tag_ids: Some(vec![gid(GlobalIdType::Tag, tag.id)]),
            ..updates()
        },
    )
    .await?;

    let parts = world
        .split(&[
            part(600, world.food),
            SplitPartInput {
                notes: Some(" half ".into()),
                ..part(400, world.coffee)
            },
        ])
        .await?;
    assert_eq!(
        parts
            .iter()
            .map(|part| (
                part.amount,
                part.category.id,
                part.is_reviewed,
                part.is_recurring,
                part.merchant_name.as_deref(),
                part.notes.as_deref(),
                part.is_split_remainder,
            ))
            .collect::<Vec<_>>(),
        [
            (Cents(600), world.food, true, true, Some("old purchase"), None, false),
            (
                Cents(400),
                world.coffee,
                true,
                true,
                Some("old purchase"),
                Some("half"),
                false
            ),
        ]
    );
    assert_eq!(
        tags_by_transaction_ids(&world.pool, &ids(&parts)).await?[&parts[0].id][0].id,
        tag.id
    );
    assert_eq!(world.tag_count(tag.id).await?, 2);
    assert_eq!(world.listed_ids().await?, ids(&parts));
    assert_eq!(
        transaction_by_id(&world.pool, world.original).await?.map(|t| t.amount),
        Some(Cents(1000))
    );
    let parents = split_parents_by_part_ids(&world.pool, &[parts[0].id, world.original]).await?;
    assert_eq!(
        parents
            .iter()
            .map(|(part_id, parent)| (*part_id, parent.id))
            .collect::<Vec<_>>(),
        [(parts[0].id, world.original)]
    );

    let matching = async |filter: TransactionsFilter| -> Result<Vec<i64>> {
        Ok(transactions(
            &world.pool,
            TransactionQuery {
                filter: Some(filter),
                ..TransactionQuery::default()
            },
        )
        .await?
        .edges
        .into_iter()
        .map(|edge| edge.node.id)
        .collect())
    };
    assert_eq!(matching(search("half")).await?, [parts[1].id]);
    let exact_amount = |amount| TransactionsFilter {
        exact_amount: Some(Cents(amount)),
        search: None,
        ..search("")
    };
    assert!(matching(exact_amount(1000)).await?.is_empty());
    assert_eq!(matching(exact_amount(600)).await?, [parts[0].id]);

    let edited = world
        .split(&[
            SplitPartInput {
                notes: Some(String::new()),
                ..kept(parts[1].id, 300, world.food)
            },
            SplitPartInput {
                merchant_name: Some(String::new()),
                tag_ids: Some(Vec::new()),
                is_hidden: Some(true),
                ..part(700, world.coffee)
            },
        ])
        .await?;
    assert_eq!(edited.len(), 2);
    assert_eq!(
        (
            edited[0].id,
            edited[0].amount,
            edited[0].category.id,
            edited[0].merchant_name.as_deref(),
            edited[0].notes.as_deref(),
        ),
        (parts[1].id, Cents(300), world.food, Some("old purchase"), None)
    );
    assert_eq!(
        (
            edited[1].amount,
            edited[1].merchant_name.as_deref(),
            edited[1].is_hidden
        ),
        (Cents(700), None, true)
    );
    assert_eq!(transaction_by_id(&world.pool, parts[0].id).await?, None);
    assert_eq!(world.tag_count(tag.id).await?, 1);
    let renamed = world
        .split(&[
            SplitPartInput {
                merchant_name: Some(String::new()),
                ..kept(edited[0].id, 300, world.food)
            },
            kept(edited[1].id, 700, world.coffee),
        ])
        .await?;
    assert_eq!(
        (renamed[0].id, renamed[0].merchant_name.as_deref()),
        (edited[0].id, None)
    );

    let restored = unsplit_transaction(&world.pool, world.original).await?;
    assert_eq!((restored.is_reviewed, restored.category.id), (false, world.food));
    assert!(world.parts().await?.is_empty());
    assert_eq!(world.listed_ids().await?, [world.original]);
    assert_eq!(world.tag_count(tag.id).await?, 1);
    Ok(())
}

#[tokio::test]
async fn rejects_invalid_splits_and_unsplits() -> Result<()> {
    let world = world().await?;
    let other = transaction(
        &world.pool,
        "new purchase",
        world.account_id,
        world.food,
        Cents(500),
        ORIGINAL_AT.parse()?,
    )
    .await?;
    let rejection = async |id: i64, parts: Vec<SplitPartInput>| {
        split_transaction(&world.pool, id, &parts)
            .await
            .unwrap_err()
            .to_string()
    };
    for (parts, message) in [
        (vec![part(1000, world.food)], SPLIT_TOO_FEW_PARTS),
        (vec![part(1000, world.food), part(0, world.coffee)], SPLIT_ZERO_PART),
        (vec![part(600, world.food), part(300, world.coffee)], SPLIT_SUM_MISMATCH),
        (vec![part(600, 0), part(400, world.coffee)], SPLIT_UNCATEGORIZED_PART),
        (
            vec![part(600, 9999), part(400, world.coffee)],
            "category 9999 not found",
        ),
        (
            vec![kept(other, 600, world.food), part(400, world.coffee)],
            SPLIT_FOREIGN_PART,
        ),
    ] {
        assert_eq!(rejection(world.original, parts).await, message);
    }
    assert_eq!(world.listed_ids().await?, [world.original, other]);
    assert_eq!(
        rejection(9999, vec![part(1, world.food), part(2, world.food)]).await,
        TRANSACTION_NOT_FOUND
    );

    sqlx::query("UPDATE transactions SET pending = 1 WHERE id = ?")
        .bind(other)
        .execute(&world.pool)
        .await?;
    assert_eq!(
        rejection(other, vec![part(200, world.food), part(300, world.coffee)]).await,
        SPLIT_PENDING
    );

    let parts = world.split(&[part(-200, world.food), part(1200, world.coffee)]).await?;
    assert_eq!(
        rejection(parts[1].id, vec![part(600, world.food), part(600, world.coffee)]).await,
        SPLIT_PART_TARGET
    );
    assert_eq!(
        rejection(
            world.original,
            vec![kept(parts[0].id, 600, world.food), kept(parts[0].id, 400, world.food)]
        )
        .await,
        SPLIT_REPEATED_PART
    );
    assert_eq!(ids(&world.parts().await?), ids(&parts));

    for id in [parts[0].id, other] {
        assert_eq!(
            unsplit_transaction(&world.pool, id).await.unwrap_err().to_string(),
            NOT_SPLIT
        );
    }
    assert_eq!(
        unsplit_transaction(&world.pool, 9999).await.unwrap_err().to_string(),
        TRANSACTION_NOT_FOUND
    );
    Ok(())
}
