use super::{
    super::super::llm_store,
    sync::{AWAITING, Original, sync},
    *,
};
use crate::transactions::SyncedTransaction;

async fn store_category(world: &World, id: i64, category_id: i64) -> Result<()> {
    sqlx::query("UPDATE transactions SET category_id = ?, staged_for_llm = 0 WHERE id = ?")
        .bind(category_id)
        .bind(id)
        .execute(&world.pool)
        .await?;
    Ok(())
}

#[tokio::test]
async fn the_fallbacks_categorize_an_unsplit_match_without_reviewing_it() -> Result<()> {
    let world = world().await?;
    world.rule(vec![fixed(1_000, world.food), rest(world.coffee)]).await?;
    let (pfc2_category, plaid_category) = seeded_pfc2(&world.pool).await?;
    let by_pfc2 = sync(
        &world,
        SyncedTransaction {
            plaid_category: Some(plaid_category),
            ..synced(1_000)
        },
    )
    .await?;
    assert_eq!(
        by_pfc2,
        Original {
            category_id: pfc2_category,
            pfc2_categorized: true,
            ..AWAITING
        }
    );

    let resynced = SyncedTransaction {
        plaid_category: None,
        ..synced(1_000)
    };
    assert_eq!(sync(&world, resynced).await?, by_pfc2);

    llm_store::apply_category(&world.pool, by_pfc2.id, world.coffee).await?;
    let by_llm = Original {
        category_id: world.coffee,
        staged_for_llm: false,
        ..AWAITING
    };
    assert_eq!(sync(&world, synced(1_000)).await?, by_llm);

    let plain = sync(
        &world,
        SyncedTransaction {
            external_id: "transaction-2".to_owned(),
            merchant_name: Some("Coffee Shop".to_owned()),
            original_name: Some("Coffee Shop".to_owned()),
            ..synced(1_000)
        },
    )
    .await?;
    llm_store::apply_category(&world.pool, plain.id, world.coffee).await?;
    assert!(
        sqlx::query_scalar::<_, bool>("SELECT is_reviewed FROM transactions WHERE id = ?")
            .bind(plain.id)
            .fetch_one(&world.pool)
            .await?
    );
    Ok(())
}

#[tokio::test]
async fn an_uncategorized_waiting_match_takes_a_fallback_that_arrives_later() -> Result<()> {
    let world = world().await?;
    world.rule(vec![fixed(1_000, world.food), rest(world.coffee)]).await?;
    let original = sync(&world, synced(1_000)).await?;
    store_category(&world, original.id, 0).await?;
    let (pfc2_category, plaid_category) = seeded_pfc2(&world.pool).await?;
    assert_eq!(
        sync(
            &world,
            SyncedTransaction {
                plaid_category: Some(plaid_category),
                ..synced(1_000)
            },
        )
        .await?,
        Original {
            category_id: pfc2_category,
            pfc2_categorized: true,
            ..AWAITING
        }
    );
    Ok(())
}

#[tokio::test]
async fn without_a_split_rule_a_resync_recomputes_an_unreviewed_category() -> Result<()> {
    let world = world().await?;
    let original = sync(&world, synced(1_000)).await?;
    store_category(&world, original.id, world.coffee).await?;
    assert_eq!(
        sync(&world, synced(1_000)).await?,
        Original {
            awaiting_split: false,
            ..AWAITING
        }
    );
    Ok(())
}

#[tokio::test]
async fn unsplit_restores_the_category_the_original_had_from_a_fallback() -> Result<()> {
    let world = world().await?;
    world.rule(vec![percent(50.0, world.food), rest(world.coffee)]).await?;
    let (pfc2_category, plaid_category) = seeded_pfc2(&world.pool).await?;
    let original = sync(
        &world,
        SyncedTransaction {
            plaid_category: Some(plaid_category),
            ..synced(1_000)
        },
    )
    .await?;
    assert!(original.is_split);
    assert_eq!(original.category_id, pfc2_category);
    let restored = unsplit_transaction(&world.pool, original.id).await?;
    assert_eq!((restored.category.id, restored.is_reviewed), (pfc2_category, false));
    Ok(())
}

#[tokio::test]
async fn unsplit_restores_the_category_stored_before_the_rule_split() -> Result<()> {
    let world = world().await?;
    let original = sync(&world, synced(1_000)).await?;
    store_category(&world, original.id, world.coffee).await?;
    world.rule(vec![percent(50.0, world.food), rest(world.food)]).await?;
    let split = sync(&world, synced(1_000)).await?;
    assert!(split.is_split);
    assert_eq!(split.category_id, world.coffee);
    let restored = unsplit_transaction(&world.pool, original.id).await?;
    assert_eq!((restored.category.id, restored.is_reviewed), (world.coffee, false));
    Ok(())
}
