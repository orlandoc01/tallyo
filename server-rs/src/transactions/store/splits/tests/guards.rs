use super::*;

#[tokio::test]
async fn existing_mutations_guard_originals_and_parts() -> Result<()> {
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
    let parts = world.split(&[part(600, world.food), part(400, world.coffee)]).await?;

    let notes = TransactionUpdates {
        notes: Some("note".into()),
        ..updates()
    };
    assert_eq!(
        update_transaction(&world.pool, world.original, &notes)
            .await
            .unwrap_err()
            .to_string(),
        EDIT_SPLIT_ORIGINAL
    );
    assert_eq!(
        update_transaction(&world.pool, parts[0].id, &notes)
            .await?
            .notes
            .as_deref(),
        Some("note")
    );
    assert_eq!(
        delete_transaction(&world.pool, parts[0].id)
            .await
            .unwrap_err()
            .to_string(),
        DELETE_SPLIT_PART
    );

    let hidden = TransactionUpdates {
        is_hidden: Some(true),
        ..updates()
    };
    let updated = bulk_update_transactions(
        &world.pool,
        Some(&global_ids(&[world.original, parts[0].id, parts[1].id])),
        None,
        Some(&hidden),
    )
    .await?;
    let mut updated_ids = ids(&updated);
    updated_ids.sort_unstable();
    assert_eq!(updated_ids, ids(&parts));
    assert!(
        !transaction_by_id(&world.pool, world.original)
            .await?
            .expect("original")
            .is_hidden
    );

    assert_eq!(
        bulk_delete_transactions(&world.pool, None, Some(&search("old"))).await?,
        0
    );
    assert_eq!(
        bulk_delete_transactions(&world.pool, Some(&global_ids(&[parts[0].id, other])), None).await?,
        1
    );
    assert_eq!(ids(&world.parts().await?), ids(&parts));
    assert_eq!(
        bulk_delete_transactions(&world.pool, Some(&global_ids(&[world.original, parts[1].id])), None).await?,
        1
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM transactions")
            .fetch_one(&world.pool)
            .await?,
        0
    );
    Ok(())
}

#[tokio::test]
async fn deleting_a_split_original_removes_its_parts_and_keeps_tag_counts() -> Result<()> {
    let world = world().await?;
    let tag = create_tag(&world.pool, "Morning", "#AABBCC").await?;
    let tagged = TransactionUpdates {
        tag_ids: Some(vec![gid(GlobalIdType::Tag, tag.id)]),
        ..updates()
    };
    update_transaction(&world.pool, world.original, &tagged).await?;
    let untagged = |amount, category| SplitPartInput {
        tag_ids: Some(Vec::new()),
        ..part(amount, category)
    };
    world
        .split(&[untagged(600, world.food), untagged(400, world.coffee)])
        .await?;
    assert_eq!(world.tag_count(tag.id).await?, 0);
    assert!(delete_transaction(&world.pool, world.original).await?);
    assert!(world.listed_ids().await?.is_empty());
    assert_eq!(world.tag_count(tag.id).await?, 0);

    let second = transaction(
        &world.pool,
        "new purchase",
        world.account_id,
        world.food,
        Cents(500),
        ORIGINAL_AT.parse()?,
    )
    .await?;
    update_transaction(&world.pool, second, &tagged).await?;
    split_transaction(&world.pool, second, &[part(200, world.food), part(300, world.coffee)]).await?;
    assert_eq!(world.tag_count(tag.id).await?, 2);
    sqlx::query("DELETE FROM accounts WHERE id = ?")
        .bind(world.account_id)
        .execute(&world.pool)
        .await?;
    assert_eq!(world.tag_count(tag.id).await?, 0);
    Ok(())
}

#[tokio::test]
async fn a_tag_row_on_a_split_original_is_not_counted() -> Result<()> {
    let world = world().await?;
    let tag = create_tag(&world.pool, "Morning", "#AABBCC").await?;
    world.split(&[part(600, world.food), part(400, world.coffee)]).await?;
    sqlx::query("INSERT INTO transaction_tags (transaction_id, tag_id) VALUES (?, ?)")
        .bind(world.original)
        .bind(tag.id)
        .execute(&world.pool)
        .await?;
    assert_eq!(world.tag_count(tag.id).await?, 0);
    sqlx::query("DELETE FROM transaction_tags WHERE transaction_id = ?")
        .bind(world.original)
        .execute(&world.pool)
        .await?;
    assert_eq!(world.tag_count(tag.id).await?, 0);
    Ok(())
}
