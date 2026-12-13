use anyhow::Result;
use sqlx::SqlitePool;

use super::*;
use crate::{
    apierror::ApiError,
    money::Cents,
    schema::CategoryKind,
    testutil::{
        store::{create_owner, seed_plaid_account, seed_plaid_item},
        transactions::{account, category, gid, part, transaction},
    },
    transactions::store::split_transaction,
};

const CUTOFF: &str = "2026-06-01T00:00:00Z";
const BEFORE_CUTOFF: &str = "2026-05-31T23:59:59Z";
const IN_WINDOW: &str = "2026-06-10T12:00:00Z";

fn patterns(merchant_pattern: Option<&str>, original_pattern: Option<&str>) -> RuleMatchInput {
    RuleMatchInput {
        merchant_pattern: merchant_pattern.map(str::to_owned),
        original_pattern: original_pattern.map(str::to_owned),
        account_ids: None,
        amount_min: None,
        amount_max: None,
    }
}

async fn posted(pool: &SqlitePool, account_id: i64, name: &str, amount: i64, at: &str) -> Result<i64> {
    transaction(pool, name, account_id, 0, Cents(amount), at.parse()?).await
}

async fn set(pool: &SqlitePool, id: i64, assignment: &str) -> Result<()> {
    sqlx::query(&format!("UPDATE transactions SET {assignment} WHERE id = ?"))
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

async fn matches(pool: &SqlitePool, input: &RuleMatchInput) -> Result<(i32, Vec<i64>)> {
    let preview = rule_match_preview(pool, input, CUTOFF.parse()?).await?;
    Ok((
        preview.total_count,
        preview.transactions.iter().map(|transaction| transaction.id).collect(),
    ))
}

struct Names {
    pool: SqlitePool,
    account_id: i64,
    merchant_only: i64,
    original_only: i64,
    renamed: i64,
}

async fn names() -> Result<Names> {
    let pool = crate::database::dbtest::open().await?;
    let account_id = account(&pool, "rule-account").await?;
    let merchant_only = posted(&pool, account_id, "Coffee Shop", 100, IN_WINDOW).await?;
    let original_only = posted(&pool, account_id, "receipt", 100, IN_WINDOW).await?;
    set(
        &pool,
        original_only,
        "merchant_name = NULL, original_name = 'COFFEE RECEIPT #12'",
    )
    .await?;
    let renamed = posted(&pool, account_id, "Cafe", 100, IN_WINDOW).await?;
    set(&pool, renamed, "original_name = 'Coffee beans'").await?;
    posted(&pool, account_id, "groceries", 100, IN_WINDOW).await?;
    Ok(Names {
        pool,
        account_id,
        merchant_only,
        original_only,
        renamed,
    })
}

#[tokio::test]
async fn no_pattern_previews_nothing_without_querying() -> Result<()> {
    let pool = crate::database::dbtest::open().await?;
    pool.close().await;
    for input in [
        patterns(None, None),
        patterns(Some(""), Some("")),
        patterns(Some("  "), Some("\t")),
    ] {
        assert_eq!(
            rule_match_preview(&pool, &input, CUTOFF.parse()?).await?,
            RuleMatchPreview::default()
        );
    }
    Ok(())
}

#[tokio::test]
async fn merchant_pattern_tests_merchant_name_falling_back_to_original_name() -> Result<()> {
    let names = names().await?;
    assert_eq!(
        matches(&names.pool, &patterns(Some(" cOfFeE "), None)).await?,
        (2, vec![names.original_only, names.merchant_only])
    );
    Ok(())
}

#[tokio::test]
async fn original_pattern_tests_original_name() -> Result<()> {
    let names = names().await?;
    assert_eq!(
        matches(&names.pool, &patterns(None, Some("COFFEE"))).await?,
        (2, vec![names.renamed, names.original_only])
    );
    Ok(())
}

#[tokio::test]
async fn either_pattern_is_enough() -> Result<()> {
    let names = names().await?;
    assert_eq!(
        matches(&names.pool, &patterns(Some("shop"), Some("beans"))).await?,
        (2, vec![names.renamed, names.merchant_only])
    );
    Ok(())
}

#[tokio::test]
async fn amount_bounds_are_inclusive_and_signed() -> Result<()> {
    let pool = crate::database::dbtest::open().await?;
    let account_id = account(&pool, "rule-account").await?;
    let refund = posted(&pool, account_id, "coffee refund", -500, IN_WINDOW).await?;
    let small = posted(&pool, account_id, "coffee small", 100, IN_WINDOW).await?;
    let medium = posted(&pool, account_id, "coffee medium", 250, IN_WINDOW).await?;
    let large = posted(&pool, account_id, "coffee large", 400, IN_WINDOW).await?;
    for (amount_min, amount_max, expected) in [
        (Some(100), None, vec![large, medium, small]),
        (None, Some(250), vec![medium, small, refund]),
        (Some(100), Some(250), vec![medium, small]),
        (Some(-500), Some(-500), vec![refund]),
    ] {
        let input = RuleMatchInput {
            amount_min: amount_min.map(Cents),
            amount_max: amount_max.map(Cents),
            ..patterns(Some("coffee"), None)
        };
        assert_eq!(matches(&pool, &input).await?, (expected.len() as i32, expected));
    }
    Ok(())
}

#[tokio::test]
async fn account_ids_limit_matches_and_reject_other_id_types() -> Result<()> {
    let pool = crate::database::dbtest::open().await?;
    let owner = create_owner(&pool, "Alex").await?;
    let (_, connection) = seed_plaid_item(&pool, &owner, "item").await?;
    let checking = seed_plaid_account(&pool, &owner, &connection, "checking").await?;
    let savings = seed_plaid_account(&pool, &owner, &connection, "savings").await?;
    let in_checking = posted(&pool, checking, "coffee checking", 100, IN_WINDOW).await?;
    let in_savings = posted(&pool, savings, "coffee savings", 100, IN_WINDOW).await?;
    let with_accounts = |account_ids| RuleMatchInput {
        account_ids,
        ..patterns(Some("coffee"), None)
    };
    for (account_ids, expected) in [
        (Some(vec![gid(GlobalIdType::Account, savings)]), vec![in_savings]),
        (Some(Vec::new()), vec![in_savings, in_checking]),
        (None, vec![in_savings, in_checking]),
    ] {
        assert_eq!(
            matches(&pool, &with_accounts(account_ids)).await?,
            (expected.len() as i32, expected)
        );
    }
    for input in [
        with_accounts(Some(vec![gid(GlobalIdType::Category, checking)])),
        RuleMatchInput {
            account_ids: Some(vec![gid(GlobalIdType::Category, checking)]),
            ..patterns(None, None)
        },
    ] {
        let err = rule_match_preview(&pool, &input, CUTOFF.parse()?).await.unwrap_err();
        assert!(err.downcast_ref::<ApiError>().is_some(), "{err:?}");
    }
    Ok(())
}

#[tokio::test]
async fn split_originals_and_parts_never_match() -> Result<()> {
    let pool = crate::database::dbtest::open().await?;
    let account_id = account(&pool, "rule-account").await?;
    let food = category(&pool, "Food", CategoryKind::Expense).await?.id;
    let original = posted(&pool, account_id, "coffee split", 1000, IN_WINDOW).await?;
    split_transaction(&pool, original, &[part(600, food), part(400, food)]).await?;
    assert_eq!(matches(&pool, &patterns(Some("coffee"), None)).await?, (0, Vec::new()));
    let whole = posted(&pool, account_id, "coffee whole", 1000, IN_WINDOW).await?;
    assert_eq!(matches(&pool, &patterns(Some("coffee"), None)).await?, (1, vec![whole]));
    Ok(())
}

#[tokio::test]
async fn window_starts_at_the_cutoff_inclusive() -> Result<()> {
    let pool = crate::database::dbtest::open().await?;
    let account_id = account(&pool, "rule-account").await?;
    posted(&pool, account_id, "coffee older", 100, BEFORE_CUTOFF).await?;
    assert_eq!(matches(&pool, &patterns(Some("coffee"), None)).await?, (0, Vec::new()));
    let at_cutoff = posted(&pool, account_id, "coffee at cutoff", 100, CUTOFF).await?;
    assert_eq!(
        matches(&pool, &patterns(Some("coffee"), None)).await?,
        (1, vec![at_cutoff])
    );
    Ok(())
}

#[tokio::test]
async fn returns_newest_four_with_full_count_and_higher_id_first_on_ties() -> Result<()> {
    let pool = crate::database::dbtest::open().await?;
    let account_id = account(&pool, "rule-account").await?;
    let newest_low_id = posted(&pool, account_id, "coffee 1", 100, "2026-06-20T12:00:00Z").await?;
    posted(&pool, account_id, "coffee 2", 100, "2026-06-02T12:00:00Z").await?;
    let third = posted(&pool, account_id, "coffee 3", 100, "2026-06-18T12:00:00Z").await?;
    posted(&pool, account_id, "coffee 4", 100, "2026-06-03T12:00:00Z").await?;
    let newest_high_id = posted(&pool, account_id, "coffee 5", 100, "2026-06-20T12:00:00Z").await?;
    let fourth = posted(&pool, account_id, "coffee 6", 100, "2026-06-17T12:00:00Z").await?;
    assert_eq!(
        matches(&pool, &patterns(Some("coffee"), None)).await?,
        (6, vec![newest_high_id, newest_low_id, third, fourth])
    );
    Ok(())
}

#[tokio::test]
async fn pending_and_staged_never_match_but_hidden_does() -> Result<()> {
    let pool = crate::database::dbtest::open().await?;
    let account_id = account(&pool, "rule-account").await?;
    let pending = posted(&pool, account_id, "coffee pending", 100, IN_WINDOW).await?;
    set(&pool, pending, "pending = 1").await?;
    assert_eq!(matches(&pool, &patterns(Some("coffee"), None)).await?, (0, Vec::new()));
    let staged = posted(&pool, account_id, "coffee staged", 100, IN_WINDOW).await?;
    set(&pool, staged, "staged_for_llm = 1").await?;
    assert_eq!(matches(&pool, &patterns(Some("coffee"), None)).await?, (0, Vec::new()));
    let hidden = posted(&pool, account_id, "coffee hidden", 100, IN_WINDOW).await?;
    set(&pool, hidden, "is_hidden = 1").await?;
    assert_eq!(
        matches(&pool, &patterns(Some("coffee"), None)).await?,
        (1, vec![hidden])
    );
    Ok(())
}

#[tokio::test]
async fn total_count_equals_the_retroactive_pass_over_posted_unstaged_rows_in_the_window() -> Result<()> {
    let names = names().await?;
    let account_id = names.account_id;
    let food = category(&names.pool, "Food", CategoryKind::Expense).await?.id;
    let original = posted(&names.pool, account_id, "coffee split", 300, IN_WINDOW).await?;
    split_transaction(&names.pool, original, &[part(200, food), part(100, food)]).await?;
    for (name, amount) in [
        ("coffee 1", 100),
        ("coffee 2", 300),
        ("coffee 3", 301),
        ("coffee 4", 99),
    ] {
        posted(&names.pool, account_id, name, amount, IN_WINDOW).await?;
    }
    let owner = create_owner(&names.pool, "Alex").await?;
    let (_, connection) = seed_plaid_item(&names.pool, &owner, "item").await?;
    let unlisted = seed_plaid_account(&names.pool, &owner, &connection, "checking").await?;
    posted(&names.pool, unlisted, "coffee unlisted", 100, IN_WINDOW).await?;
    let account_ids = [account_id];
    let retroactive = queries::retroactive_rule_transaction_ids(
        &names.pool,
        queries::RetroactiveRuleTransactionIDsParams {
            merchant_pattern: Some("coffee"),
            original_pattern: Some("beans"),
            amount_min: Some(100),
            amount_max: Some(300),
            account_ids: Some(&account_ids),
        },
    )
    .await?;
    let input = RuleMatchInput {
        account_ids: Some(vec![gid(GlobalIdType::Account, account_id)]),
        amount_min: Some(Cents(100)),
        amount_max: Some(Cents(300)),
        ..patterns(Some("Coffee"), Some("Beans"))
    };
    let (total_count, _) = matches(&names.pool, &input).await?;
    assert_eq!(total_count, 5);
    assert_eq!(total_count as usize, retroactive.len());
    Ok(())
}
