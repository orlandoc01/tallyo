use anyhow::{Context, Result};
use serde_json::{Value, json};
use sqlx::SqlitePool;

use super::{MIGRATOR, dbtest};
use crate::testutil::store::{create_owner, seed_plaid_investment_account, seed_plaid_item};

struct SeededTransaction {
    external_id: &'static str,
    source: &'static str,
    amount_cents: i64,
    raw_provider_json: Option<String>,
    parent_external_id: Option<&'static str>,
    expected_cents: i64,
}

fn investment_json(transaction_type: &str, subtype: &str, amount: impl Into<Value>) -> Option<String> {
    let amount: Value = amount.into();
    Some(
        json!({"investment_transaction_id": "itx", "type": transaction_type, "subtype": subtype, "amount": amount})
            .to_string(),
    )
}

fn plaid(
    external_id: &'static str,
    amount_cents: i64,
    raw_provider_json: Option<String>,
    expected_cents: i64,
) -> SeededTransaction {
    SeededTransaction {
        external_id,
        source: "plaid",
        amount_cents,
        raw_provider_json,
        parent_external_id: None,
        expected_cents,
    }
}

fn split_part(
    external_id: &'static str,
    parent_external_id: &'static str,
    amount_cents: i64,
    expected_cents: i64,
) -> SeededTransaction {
    SeededTransaction {
        external_id,
        source: "split",
        amount_cents,
        raw_provider_json: None,
        parent_external_id: Some(parent_external_id),
        expected_cents,
    }
}

async fn seed_transaction(pool: &SqlitePool, account_id: i64, transaction: &SeededTransaction) -> Result<()> {
    sqlx::query(
        "INSERT INTO transactions \
         (account_id, amount_cents, category_id, datetime, posted_datetime, external_id, source, raw_provider_json, parent_id) \
         VALUES (?, ?, (SELECT MIN(id) FROM categories), '2026-06-18T12:00:00Z', '2026-06-18T12:00:00Z', ?, ?, ?, \
         (SELECT id FROM transactions WHERE external_id = ?))",
    )
    .bind(account_id)
    .bind(transaction.amount_cents)
    .bind(transaction.external_id)
    .bind(transaction.source)
    .bind(transaction.raw_provider_json.as_deref())
    .bind(transaction.parent_external_id)
    .execute(pool)
    .await?;
    Ok(())
}

async fn amounts_by_external_id(pool: &SqlitePool) -> Result<Vec<(String, i64)>> {
    Ok(
        sqlx::query_as("SELECT external_id, amount_cents FROM transactions ORDER BY id")
            .fetch_all(pool)
            .await?,
    )
}

#[tokio::test]
async fn migration_14_negates_only_investment_rows_that_still_carry_plaids_sign() -> Result<()> {
    let pool = dbtest::open().await?;
    let owner = create_owner(&pool, "Owner").await?;
    let (_, connection) = seed_plaid_item(&pool, &owner, "item").await?;
    let account_id = seed_plaid_investment_account(&pool, &owner, &connection, "invest").await?;
    let seeded = [
        plaid(
            "contribution",
            10_000,
            investment_json("buy", "contribution", 100.0),
            -10_000,
        ),
        plaid(
            "already-negated",
            -10_000,
            investment_json("buy", "contribution", 100.0),
            -10_000,
        ),
        plaid(
            "integer-amount",
            10_000,
            investment_json("buy", "contribution", 100),
            -10_000,
        ),
        plaid("zero-amount", 0, investment_json("buy", "contribution", 0.0), 0),
        plaid(
            "distribution",
            -5_000,
            investment_json("sell", "distribution", -50.0),
            5_000,
        ),
        plaid("split", 8_000, investment_json("buy", "contribution", 80.0), -8_000),
        split_part("split-part-1", "split", 6_000, -6_000),
        split_part("split-part-2", "split", 2_000, -2_000),
        plaid(
            "cash-contribution",
            -10_000,
            investment_json("cash", "contribution", -100.0),
            -10_000,
        ),
        plaid("buy", 10_000, investment_json("buy", "buy", 100.0), 10_000),
        plaid("sell", -10_000, investment_json("sell", "sell", -100.0), -10_000),
        plaid(
            "not-an-investment",
            10_000,
            Some(json!({"type": "buy", "subtype": "contribution", "amount": 100.0}).to_string()),
            10_000,
        ),
        plaid("invalid-json", 10_000, Some("{".to_owned()), 10_000),
        plaid("no-raw-payload", 10_000, None, 10_000),
        SeededTransaction {
            source: "simplefin",
            ..plaid(
                "other-source",
                10_000,
                investment_json("buy", "contribution", 100.0),
                10_000,
            )
        },
    ];
    for transaction in &seeded {
        seed_transaction(&pool, account_id, transaction).await?;
    }
    let migration = MIGRATOR
        .migrations
        .iter()
        .find(|migration| migration.version == 14)
        .context("migration 14 is registered")?;
    let expected = seeded
        .iter()
        .map(|transaction| (transaction.external_id.to_owned(), transaction.expected_cents))
        .collect::<Vec<_>>();

    for _ in 0..2 {
        sqlx::raw_sql(&migration.sql).execute(&pool).await?;
        assert_eq!(amounts_by_external_id(&pool).await?, expected);
    }
    Ok(())
}

#[tokio::test]
async fn migration_15_makes_existing_tax_profiles_standard_and_adds_deductions() -> Result<()> {
    let pool = dbtest::open().await?;
    let owner = create_owner(&pool, "Owner").await?;
    sqlx::raw_sql("DROP TABLE tax_deductions; ALTER TABLE tax_profiles DROP COLUMN deduction_method")
        .execute(&pool)
        .await?;
    sqlx::query(
        "INSERT INTO tax_profiles (owner_id, year, filing_status, resident_state) VALUES (?, 2026, 'SINGLE', 'CA')",
    )
    .bind(owner.id)
    .execute(&pool)
    .await?;
    let migration = MIGRATOR
        .migrations
        .iter()
        .find(|migration| migration.version == 15)
        .context("migration 15 is registered")?;

    sqlx::raw_sql(&migration.sql).execute(&pool).await?;

    let methods: Vec<(String,)> = sqlx::query_as("SELECT deduction_method FROM tax_profiles")
        .fetch_all(&pool)
        .await?;
    assert_eq!(methods, [("STANDARD".to_owned(),)]);
    let unset = sqlx::query("UPDATE tax_profiles SET deduction_method = NULL")
        .execute(&pool)
        .await;
    assert!(unset.is_err(), "the column is NOT NULL");

    sqlx::raw_sql(
        "INSERT INTO tax_deductions (profile_id, deduction_group, name, amount_cents)
         SELECT id, 'MORTGAGE_INTEREST', 'Bank', 120000 FROM tax_profiles",
    )
    .execute(&pool)
    .await?;
    let orphan = sqlx::raw_sql(
        "INSERT INTO tax_deductions (profile_id, deduction_group, name, amount_cents) VALUES (999, 'OTHER', 'Bank', 1)",
    )
    .execute(&pool)
    .await;
    assert!(orphan.is_err(), "a deduction needs its profile");
    let stamped: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM tax_deductions WHERE created_at = updated_at AND updated_at LIKE '20%Z'")
            .fetch_one(&pool)
            .await?;
    assert_eq!(stamped, (1,));
    sqlx::raw_sql("DELETE FROM tax_profiles").execute(&pool).await?;
    let left: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM tax_deductions")
        .fetch_one(&pool)
        .await?;
    assert_eq!(left, (0,), "deleting a profile takes its deductions");
    Ok(())
}
