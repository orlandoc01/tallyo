use anyhow::Result;
use sqlx::SqlitePool;

use super::{backdate, backdated, ca_profile, deduction_input, estimate, fixture, message};
use crate::{
    money::Cents,
    schema::{FilingStatus, TaxDeductionGroup, UpdateTaxDeductionInput},
    taxes::{
        AMOUNT_TOO_LARGE, NEGATIVE_AMOUNT, NO_PROFILE, create_tax_deduction, delete_owner, delete_tax_deduction,
        delete_tax_profile, update_tax_deduction,
    },
    testutil::store::create_owner,
};

fn update(group: Option<TaxDeductionGroup>, name: Option<&str>, amount: Option<i64>) -> UpdateTaxDeductionInput {
    UpdateTaxDeductionInput {
        id: String::new().into(),
        group,
        name: name.map(str::to_owned),
        amount: amount.map(Cents),
    }
}

async fn stored(pool: &SqlitePool) -> Result<i64> {
    Ok(sqlx::query_scalar("SELECT COUNT(*) FROM tax_deductions")
        .fetch_one(pool)
        .await?)
}

#[tokio::test]
async fn deductions_are_created_overlaid_on_update_and_deleted() -> Result<()> {
    let (pool, owner) = fixture().await?;
    assert_eq!(
        message(
            create_tax_deduction(
                &pool,
                owner.id,
                deduction_input(TaxDeductionGroup::Other, "Bank", 1_000)
            )
            .await
            .unwrap_err()
        ),
        NO_PROFILE
    );
    ca_profile(&pool, &owner).await?;
    let created = create_tax_deduction(
        &pool,
        owner.id,
        deduction_input(TaxDeductionGroup::MortgageInterest, "Bank", 1_234_567),
    )
    .await?;
    assert_eq!(
        (
            created.owner.name.as_str(),
            created.group,
            created.name.as_str(),
            created.amount
        ),
        ("Alex", TaxDeductionGroup::MortgageInterest, "Bank", Cents(1_234_567))
    );
    backdate(&pool, "tax_deductions", created.id).await?;

    let regrouped = update_tax_deduction(&pool, created.id, update(Some(TaxDeductionGroup::Other), None, None)).await?;
    assert_eq!(
        (regrouped.group, regrouped.name.as_str(), regrouped.amount),
        (TaxDeductionGroup::Other, "Bank", Cents(1_234_567))
    );
    assert!(regrouped.updated_at > backdated());
    let untouched = update_tax_deduction(&pool, created.id, update(None, None, None)).await?;
    assert_eq!(
        (untouched.id, untouched.group, untouched.name.as_str(), untouched.amount),
        (created.id, TaxDeductionGroup::Other, "Bank", Cents(1_234_567))
    );
    let renamed = update_tax_deduction(&pool, created.id, update(None, Some("Savings"), Some(0))).await?;
    assert_eq!(
        (renamed.group, renamed.name.as_str(), renamed.amount),
        (TaxDeductionGroup::Other, "Savings", Cents(0))
    );

    assert_eq!(
        message(
            update_tax_deduction(&pool, created.id + 1, update(None, None, None))
                .await
                .unwrap_err()
        ),
        format!("tax deduction {} not found", created.id + 1)
    );
    assert!(!delete_tax_deduction(&pool, created.id + 1).await?);
    assert!(delete_tax_deduction(&pool, created.id).await?);
    assert!(!delete_tax_deduction(&pool, created.id).await?);
    assert_eq!(stored(&pool).await?, 0);
    Ok(())
}

#[tokio::test]
async fn deduction_amounts_stay_within_bounds() -> Result<()> {
    let (pool, owner) = fixture().await?;
    ca_profile(&pool, &owner).await?;
    for (amount, expected) in [(-1, NEGATIVE_AMOUNT), (100_000_000_001, AMOUNT_TOO_LARGE)] {
        let rejected = create_tax_deduction(
            &pool,
            owner.id,
            deduction_input(TaxDeductionGroup::StateLocalTax, "Bank", amount),
        );
        assert_eq!(message(rejected.await.unwrap_err()), expected);
    }
    let largest = create_tax_deduction(
        &pool,
        owner.id,
        deduction_input(TaxDeductionGroup::StateLocalTax, "Bank", 100_000_000_000),
    )
    .await?;
    for (amount, expected) in [(-1, NEGATIVE_AMOUNT), (100_000_000_001, AMOUNT_TOO_LARGE)] {
        let rejected = update_tax_deduction(&pool, largest.id, update(None, None, Some(amount)));
        assert_eq!(message(rejected.await.unwrap_err()), expected);
    }
    assert_eq!(stored(&pool).await?, 1);
    Ok(())
}

#[tokio::test]
async fn deductions_follow_their_profile() -> Result<()> {
    let (pool, alex) = fixture().await?;
    let sam = create_owner(&pool, "Sam").await?;
    let alex_profile = ca_profile(&pool, &alex).await?;
    ca_profile(&pool, &sam).await?;
    create_tax_deduction(
        &pool,
        alex.id,
        deduction_input(TaxDeductionGroup::CharitableGift, "Bank", 50_000),
    )
    .await?;
    create_tax_deduction(
        &pool,
        alex.id,
        deduction_input(TaxDeductionGroup::Other, "Savings", 20_000),
    )
    .await?;
    create_tax_deduction(
        &pool,
        sam.id,
        deduction_input(TaxDeductionGroup::MedicalExpense, "Acme Corp", 30_000),
    )
    .await?;

    super::profile(&pool, &alex, FilingStatus::HeadOfHousehold, "CA").await?;
    let estimate = estimate(&pool, &alex, 2026).await?.unwrap();
    assert_eq!(
        estimate
            .deductions
            .iter()
            .map(|deduction| (deduction.owner.name.as_str(), deduction.name.as_str()))
            .collect::<Vec<_>>(),
        [("Alex", "Bank"), ("Alex", "Savings")],
        "set_tax_profile keeps the lines, in insertion order"
    );
    assert!(!estimate.has_source_data, "deductions are not source data");

    assert!(delete_tax_profile(&pool, alex_profile.id).await?.success);
    assert_eq!(stored(&pool).await?, 1);
    assert!(delete_owner(&pool, sam.id).await?);
    assert_eq!(stored(&pool).await?, 0);
    Ok(())
}
