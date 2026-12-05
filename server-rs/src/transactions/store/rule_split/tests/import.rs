use super::{
    super::super::llm_store,
    sync::{AWAITING, sync},
    *,
};
use crate::transactions::ImportRow;

fn row(external_id: &str, source: &str, category: &str) -> Result<ImportRow> {
    Ok(ImportRow {
        row_num: 1,
        external_id: external_id.into(),
        source: source.into(),
        account_id: "split-account".into(),
        datetime: "2026-01-01T12:00:00Z".parse()?,
        posted_datetime: "2026-01-01T12:00:00Z".parse()?,
        amount: Cents(1_000),
        merchant_name: "Grocery".into(),
        original_name: String::new(),
        category: category.into(),
        notes: String::new(),
        is_recurring: false,
        is_hidden: false,
        split_of: String::new(),
    })
}

async fn review_state(world: &World, id: i64) -> Result<(bool, bool)> {
    sqlx::query_as("SELECT is_reviewed, awaiting_split FROM transactions WHERE id = ?")
        .bind(id)
        .fetch_one(&world.pool)
        .await
        .map_err(Into::into)
}

#[tokio::test]
async fn a_csv_import_never_splits_and_leaves_the_match_unreviewed() -> Result<()> {
    let world = world().await?;
    let tag = create_tag(&world.pool, "Household", "#AABBCC").await?;
    create_rule(
        &world.pool,
        CreateRuleInput {
            changes: TransactionUpdates {
                tag_ids: Some(vec![gid(GlobalIdType::Tag, tag.id)]),
                is_hidden: Some(true),
                ..updates()
            },
            ..rule_input(vec![percent(50.0, world.food), rest(world.coffee)])
        },
    )
    .await?;
    let result = import_transactions(&world.pool, &[row("imported", "", "")?]).await?;
    assert_eq!((result.processed, result.skipped), (1, 0));
    let id = sqlx::query_scalar::<_, i64>("SELECT id FROM transactions")
        .fetch_one(&world.pool)
        .await?;
    let imported = transaction_by_id(&world.pool, id).await?.expect("imported row");
    assert_eq!(
        (imported.is_reviewed, imported.category.id, imported.is_hidden),
        (false, 0, true)
    );
    assert!(world.parts(id).await?.is_empty());
    assert_eq!(tags_by_transaction_ids(&world.pool, &[id]).await?[&id][0].id, tag.id);
    Ok(())
}

#[tokio::test]
async fn an_imported_match_stays_unreviewed_when_the_llm_categorizes_it() -> Result<()> {
    let world = world().await?;
    world.rule(vec![percent(50.0, world.food), rest(world.coffee)]).await?;
    import_transactions(&world.pool, &[row("imported", "", "")?]).await?;
    let id = sqlx::query_scalar::<_, i64>("SELECT id FROM transactions")
        .fetch_one(&world.pool)
        .await?;
    assert_eq!(review_state(&world, id).await?, (false, true));
    assert_eq!(llm_store::stage_uncategorized(&world.pool).await?, 1);
    llm_store::apply_category(&world.pool, id, world.coffee).await?;
    assert_eq!(review_state(&world, id).await?, (false, true));
    Ok(())
}

#[tokio::test]
async fn a_reimport_that_names_a_category_reviews_a_waiting_match_and_clears_its_flag() -> Result<()> {
    let world = world().await?;
    world.rule(vec![fixed(1_000, world.food), rest(world.coffee)]).await?;
    let original = sync(&world, synced(1_000)).await?;
    assert_eq!(original, AWAITING);
    import_transactions(&world.pool, &[row("transaction", "plaid", "Coffee")?]).await?;
    assert_eq!(review_state(&world, original.id).await?, (true, false));
    Ok(())
}
