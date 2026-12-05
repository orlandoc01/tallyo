use super::*;

#[tokio::test]
async fn retroactive_rules_and_llm_staging_skip_splits() -> Result<()> {
    let world = world().await?;
    let control = transaction(
        &world.pool,
        "new purchase",
        world.account_id,
        world.food,
        Cents(500),
        ORIGINAL_AT.parse()?,
    )
    .await?;
    world.split(&[part(600, world.food), part(400, world.coffee)]).await?;
    world.follow_amount(1100).await?;
    let before = world.parts().await?;
    assert_eq!(
        before.iter().map(|part| part.is_split_remainder).collect::<Vec<_>>(),
        [false, false, true]
    );

    let (_, retroactively_updated) = create_rule(
        &world.pool,
        CreateRuleInput {
            merchant_pattern: Some("purchase".into()),
            original_pattern: None,
            changes: TransactionUpdates {
                category_id: Some(gid(GlobalIdType::Category, world.coffee)),
                ..updates()
            },
            account_ids: None,
            amount_min: None,
            amount_max: None,
            priority: None,
            apply_retroactively: Some(true),
            split: None,
        },
    )
    .await?;
    assert_eq!(retroactively_updated, 1);
    assert_eq!(
        transaction_by_id(&world.pool, control)
            .await?
            .expect("control")
            .category
            .id,
        world.coffee
    );
    assert_eq!(world.parts().await?, before);
    assert_eq!(
        transaction_by_id(&world.pool, world.original)
            .await?
            .expect("original")
            .category
            .id,
        world.food
    );

    assert_eq!(llm_store::stage_uncategorized(&world.pool).await?, 0);
    sqlx::query("UPDATE transactions SET staged_for_llm = 1")
        .execute(&world.pool)
        .await?;
    assert_eq!(
        llm_store::uncategorized_for_llm(&world.pool, 10)
            .await?
            .into_iter()
            .map(|transaction| transaction.id)
            .collect::<Vec<_>>(),
        [control]
    );
    sqlx::query("UPDATE transactions SET staged_for_llm = 0")
        .execute(&world.pool)
        .await?;

    let examples = llm_store::top_merchant_examples(&world.pool, 10).await?;
    assert_eq!(
        examples
            .iter()
            .map(|example| (example.merchant_name.as_str(), example.category_id))
            .collect::<Vec<_>>(),
        [("new purchase", world.coffee)]
    );
    let similar = llm_store::similar_examples_by_key(&world.pool, &["old".to_owned(), "new".to_owned()]).await?;
    assert_eq!(similar.keys().collect::<Vec<_>>(), ["new"]);
    Ok(())
}

#[tokio::test]
async fn category_deletion_ignores_a_split_originals_stored_category() -> Result<()> {
    let world = world().await?;
    world.split(&[part(600, world.coffee), part(400, world.coffee)]).await?;
    assert_eq!(
        delete_category(&world.pool, world.coffee)
            .await
            .unwrap_err()
            .to_string(),
        "cannot delete category with 2 transactions; reassign them first"
    );
    assert!(delete_category(&world.pool, world.food).await?);
    assert_eq!(
        transaction_by_id(&world.pool, world.original)
            .await?
            .expect("original")
            .category
            .id,
        0
    );
    Ok(())
}

#[tokio::test]
async fn recurring_charges_track_the_original_and_flag_its_parts() -> Result<()> {
    let pool = crate::database::dbtest::open().await?;
    let owner = create_owner(&pool, "Alex").await?;
    let (item_id, connection) = seed_plaid_item(&pool, &owner, "item").await?;
    let account_id = seed_plaid_account(&pool, &owner, &connection, "account").await?;
    let food = category(&pool, "Food", CategoryKind::Expense).await?.id;
    let coffee = category(&pool, "Coffee", CategoryKind::Expense).await?.id;
    let plaid_transaction = async |external_id: &'static str, category_id: i64, datetime: &str| -> Result<i64> {
        Ok(queries::insert_transaction(
            &pool,
            queries::InsertTransactionParams {
                source: "plaid",
                external_id,
                account_id,
                amount_cents: Cents(1000),
                datetime: datetime.parse::<chrono::DateTime<chrono::Utc>>()?.into(),
                posted_datetime: datetime.parse::<chrono::DateTime<chrono::Utc>>()?.into(),
                merchant_name: Some("Subscription"),
                original_name: None,
                category_id,
                is_reviewed: true,
                is_recurring: false,
                is_hidden: false,
                notes: None,
            },
        )
        .await?
        .id)
    };
    let earlier = plaid_transaction("transaction", coffee, "2026-08-01T12:00:00Z").await?;
    let original = plaid_transaction("transaction-2", food, "2026-09-01T12:00:00Z").await?;
    split_transaction(&pool, original, &[part(600, coffee), part(400, coffee)]).await?;

    let draft = RecurringChargeDraft {
        external_id: "stream".to_owned(),
        account_id: "account".to_owned(),
        description: "Subscription".to_owned(),
        merchant_name: Some("Subscription".to_owned()),
        frequency: "MONTHLY".to_owned(),
        status: "MATURE".to_owned(),
        is_active: true,
        average_amount: Cents(1000),
        last_amount: Cents(1000),
        first_date: "2026-08-01".to_owned(),
        last_date: "2026-09-01".to_owned(),
        is_user_modified: false,
        transaction_ids: vec!["transaction".to_owned(), "transaction-2".to_owned()],
    };
    let mut connection = pool.acquire().await?;
    let charge_id = recurring_write::upsert_recurring_charge(&mut connection, &draft).await?;
    recurring_write::replace_charge_transactions(&mut connection, charge_id, &draft.transaction_ids).await?;
    recurring_write::mark_recurring_from_streams(&mut connection, item_id).await?;
    drop(connection);

    let parts = split_parts_by_original_ids(&pool, &[original])
        .await?
        .remove(&original)
        .expect("parts");
    assert!(parts.iter().all(|part| part.is_recurring));
    let charge = recurring_charge_by_id(&pool, charge_id).await?.expect("charge");
    let mut listed = charge
        .transactions
        .iter()
        .map(|transaction| (transaction.id, transaction.amount))
        .collect::<Vec<_>>();
    listed.sort_unstable();
    assert_eq!(listed, [(earlier, Cents(1000)), (original, Cents(1000))]);
    assert_eq!(charge.category.map(|category| category.id), Some(coffee));

    let mut connection = pool.acquire().await?;
    recurring_write::replace_charge_transactions(&mut connection, charge_id, &["transaction".to_owned()]).await?;
    recurring_write::mark_recurring_from_streams(&mut connection, item_id).await?;
    drop(connection);
    let parts = split_parts_by_original_ids(&pool, &[original])
        .await?
        .remove(&original)
        .expect("parts");
    assert!(parts.iter().all(|part| !part.is_recurring));
    Ok(())
}

#[tokio::test]
async fn an_unreviewed_split_original_is_never_categorized_by_the_llm() -> Result<()> {
    let world = world().await?;
    let unreviewed = transaction(
        &world.pool,
        "new purchase",
        world.account_id,
        0,
        Cents(500),
        ORIGINAL_AT.parse()?,
    )
    .await?;
    split_transaction(
        &world.pool,
        unreviewed,
        &[part(200, world.food), part(300, world.coffee)],
    )
    .await?;
    let stored = async || -> Result<(bool, i64, bool)> {
        Ok(
            sqlx::query_as("SELECT staged_for_llm, category_id, is_reviewed FROM transactions WHERE id = ?")
                .bind(unreviewed)
                .fetch_one(&world.pool)
                .await?,
        )
    };

    assert_eq!(llm_store::stage_uncategorized(&world.pool).await?, 0);
    assert_eq!(stored().await?, (false, 0, false));
    llm_store::apply_category(&world.pool, unreviewed, world.food).await?;
    assert_eq!(stored().await?, (false, 0, false));
    Ok(())
}
