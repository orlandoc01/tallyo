use super::{super::super::sync::upsert_synced_transaction, *};
use crate::transactions::{SyncedTransaction, TransactionQuery};

#[derive(Debug, PartialEq, sqlx::FromRow)]
pub(super) struct Original {
    pub(super) id: i64,
    pub(super) is_split: bool,
    pub(super) is_reviewed: bool,
    pub(super) category_id: i64,
    pub(super) staged_for_llm: bool,
    pub(super) pfc2_categorized: bool,
    pub(super) awaiting_split: bool,
}

pub(super) async fn sync(world: &World, transaction: SyncedTransaction) -> Result<Original> {
    let mut connection = world.pool.acquire().await?;
    upsert_synced_transaction(&mut connection, &transaction).await?;
    sqlx::query_as(
        "SELECT id, is_split, is_reviewed, category_id, staged_for_llm, pfc2_categorized, awaiting_split FROM transactions WHERE external_id = ?",
    )
    .bind(&transaction.external_id)
    .fetch_one(&mut *connection)
    .await
    .map_err(Into::into)
}

#[derive(Debug, PartialEq, sqlx::FromRow)]
pub(super) struct StoredFlags {
    pub(super) merchant_name: Option<String>,
    pub(super) is_hidden: bool,
    pub(super) is_recurring: bool,
    pub(super) pending: bool,
}

// transaction_by_id hides a row staged for the LLM.
pub(super) async fn stored_flags(world: &World, id: i64) -> Result<StoredFlags> {
    sqlx::query_as("SELECT merchant_name, is_hidden, is_recurring, pending FROM transactions WHERE id = ?")
        .bind(id)
        .fetch_one(&world.pool)
        .await
        .map_err(Into::into)
}

pub(super) async fn amounts(world: &World, original_id: i64) -> Result<Vec<Cents>> {
    Ok(world.parts(original_id).await?.iter().map(|part| part.amount).collect())
}

pub(super) const SPLIT: Original = Original {
    id: 1,
    is_split: true,
    is_reviewed: true,
    category_id: 0,
    staged_for_llm: false,
    pfc2_categorized: false,
    awaiting_split: false,
};

pub(super) const AWAITING: Original = Original {
    id: 1,
    is_split: false,
    is_reviewed: false,
    category_id: 0,
    staged_for_llm: true,
    pfc2_categorized: false,
    awaiting_split: true,
};

#[tokio::test]
async fn a_new_posted_match_is_split_by_the_template_and_reviewed() -> Result<()> {
    let world = world().await?;
    world.rule(vec![percent(45.0, world.food), rest(world.coffee)]).await?;
    let original = sync(&world, synced(1_230)).await?;
    assert_eq!(original, SPLIT);
    let parts = world.parts(original.id).await?;
    assert_eq!(
        parts
            .iter()
            .map(|part| (
                part.amount,
                part.category.id,
                part.is_reviewed,
                part.is_split_remainder,
                part.pending
            ))
            .collect::<Vec<_>>(),
        [
            (Cents(554), world.food, true, false, false),
            (Cents(676), world.coffee, true, false, false),
        ]
    );
    let mut listed = transactions(&world.pool, TransactionQuery::default())
        .await?
        .edges
        .into_iter()
        .map(|edge| edge.node.id)
        .collect::<Vec<_>>();
    listed.sort_unstable();
    assert_eq!(listed, [parts[0].id, parts[1].id]);
    assert!(transaction_by_id(&world.pool, original.id).await?.is_some());
    Ok(())
}

#[tokio::test]
async fn rule_actions_reach_every_part_and_a_line_adds_its_own() -> Result<()> {
    let world = world().await?;
    let rule_tag = create_tag(&world.pool, "Household", "#AABBCC").await?;
    let line_tag = create_tag(&world.pool, "Morning", "#AABBCC").await?;
    create_rule(
        &world.pool,
        CreateRuleInput {
            changes: TransactionUpdates {
                merchant_name: Some("Grocer".into()),
                tag_ids: Some(vec![gid(GlobalIdType::Tag, rule_tag.id)]),
                is_recurring: Some(true),
                ..updates()
            },
            ..rule_input(vec![
                RuleSplitLineInput {
                    merchant_name: Some("Cafe".into()),
                    notes: Some("beans".into()),
                    tag_ids: Some(vec![gid(GlobalIdType::Tag, line_tag.id)]),
                    is_hidden: Some(true),
                    ..fixed(300, world.coffee)
                },
                rest(world.food),
            ])
        },
    )
    .await?;
    let original = sync(&world, synced(1_000)).await?;
    let stored = transaction_by_id(&world.pool, original.id).await?.expect("original");
    assert_eq!(
        (stored.merchant_name.as_deref(), stored.is_recurring, stored.is_hidden),
        (Some("Grocer"), true, false)
    );
    let parts = world.parts(original.id).await?;
    let tags = tags_by_transaction_ids(&world.pool, &[original.id, parts[0].id, parts[1].id]).await?;
    let tag_ids = |id: i64| {
        let mut ids = tags[&id].iter().map(|tag| tag.id).collect::<Vec<_>>();
        ids.sort_unstable();
        ids
    };
    assert_eq!(tag_ids(original.id), [rule_tag.id]);
    assert_eq!(
        (
            parts[0].amount,
            parts[0].merchant_name.as_deref(),
            parts[0].notes.as_deref(),
            parts[0].is_hidden,
            parts[0].is_recurring,
            tag_ids(parts[0].id),
        ),
        (
            Cents(300),
            Some("Cafe"),
            Some("beans"),
            true,
            true,
            vec![rule_tag.id, line_tag.id]
        )
    );
    assert_eq!(
        (
            parts[1].amount,
            parts[1].merchant_name.as_deref(),
            parts[1].notes.as_deref(),
            parts[1].is_hidden,
            parts[1].is_recurring,
            tag_ids(parts[1].id),
        ),
        (Cents(700), Some("Grocer"), None, false, true, vec![rule_tag.id])
    );
    assert_eq!(
        tag_by_id(&world.pool, rule_tag.id)
            .await?
            .expect("tag")
            .transaction_count,
        2
    );
    Ok(())
}

#[tokio::test]
async fn a_rule_that_hides_hides_the_original_and_every_part() -> Result<()> {
    let world = world().await?;
    create_rule(
        &world.pool,
        CreateRuleInput {
            changes: TransactionUpdates {
                is_hidden: Some(true),
                ..updates()
            },
            ..rule_input(vec![fixed(300, world.coffee), rest(world.food)])
        },
    )
    .await?;
    let original = sync(&world, synced(1_000)).await?;
    assert!(
        transaction_by_id(&world.pool, original.id)
            .await?
            .expect("original")
            .is_hidden
    );
    assert!(world.parts(original.id).await?.iter().all(|part| part.is_hidden));
    Ok(())
}

#[tokio::test]
async fn a_line_that_computes_to_zero_makes_no_part() -> Result<()> {
    let world = world().await?;
    world
        .rule(vec![
            fixed(600, world.food),
            percent(0.01, world.coffee),
            fixed(400, world.coffee),
            rest(world.food),
        ])
        .await?;
    let original = sync(&world, synced(1_000)).await?;
    assert!(original.is_split);
    let parts = world.parts(original.id).await?;
    assert_eq!(
        parts
            .iter()
            .map(|part| (part.amount, part.category.id))
            .collect::<Vec<_>>(),
        [(Cents(600), world.food), (Cents(400), world.coffee)]
    );
    Ok(())
}
