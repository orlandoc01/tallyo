use anyhow::Result;
use sqlx::SqlitePool;

use super::{deduction_input, estimate, fixture, method_input, pay_stub_input, profile, profile_input};
use crate::{
    accounts::Owner,
    money::Cents,
    schema::{
        CreateTaxItemInput, CreateTaxPayStubInput, DeductionMethod, FilingStatus, TaxDeductionGroup, TaxEstimate,
        TaxItemGroup,
    },
    taxes::{
        ZERO, create_tax_deduction, create_tax_item, create_tax_pay_stub, set_tax_deduction_method, set_tax_profile,
    },
    testutil::store::create_owner,
};

async fn itemizing_pair(pool: &SqlitePool, alex: &Owner, sam: &Owner, filing_status: FilingStatus) -> Result<()> {
    set_tax_profile(pool, alex.id, Some(sam.id), profile_input(2026, filing_status, "CA")).await?;
    set_tax_deduction_method(pool, alex.id, method_input(2026, DeductionMethod::Itemized)).await?;
    for (owner, wages, state_withheld, sdi_withheld) in
        [(alex, 9_000_000, 400_000, 100_000), (sam, 6_000_000, 250_000, 70_000)]
    {
        create_tax_pay_stub(
            pool,
            owner.id,
            CreateTaxPayStubInput {
                medicare_wages: Cents(wages),
                state_withheld: Cents(state_withheld),
                sdi_withheld: Some(Cents(sdi_withheld)),
                ..pay_stub_input(2026)
            },
        )
        .await?;
    }
    for (owner, group, name, amount) in [
        (alex, TaxDeductionGroup::MortgageInterest, "Bank", 2_400_000),
        (sam, TaxDeductionGroup::CharitableGift, "Savings", 200_000),
        (alex, TaxDeductionGroup::StateLocalTax, "Acme Corp", 300_000),
    ] {
        create_tax_deduction(pool, owner.id, deduction_input(group, name, amount)).await?;
    }
    Ok(())
}

fn deduction_names(estimate: &TaxEstimate) -> Vec<(&str, &str)> {
    estimate
        .deductions
        .iter()
        .map(|deduction| (deduction.owner.name.as_str(), deduction.name.as_str()))
        .collect()
}

#[tokio::test]
async fn a_joint_itemized_estimate_counts_each_spouse_once_from_either_side() -> Result<()> {
    let (pool, alex) = fixture().await?;
    let sam = create_owner(&pool, "Sam").await?;
    itemizing_pair(&pool, &alex, &sam, FilingStatus::MarriedFilingJointly).await?;

    let from_alex = estimate(&pool, &alex, 2026).await?.unwrap();
    let from_sam = estimate(&pool, &sam, 2026).await?.unwrap();
    assert_eq!(
        deduction_names(&from_alex),
        [("Alex", "Bank"), ("Alex", "Acme Corp"), ("Sam", "Savings")]
    );
    assert_eq!(
        deduction_names(&from_sam),
        [("Sam", "Savings"), ("Alex", "Bank"), ("Alex", "Acme Corp")]
    );
    let computation = from_alex.computation.unwrap();
    assert_eq!(Some(&computation), from_sam.computation.as_ref());

    let federal = computation.federal;
    let itemized = &federal.itemized;
    assert_eq!(computation.income.federal_agi, Cents(15_000_000));
    assert_eq!(
        (
            itemized.state_withheld,
            itemized.state_disability_insurance,
            itemized.state_estimated_payments
        ),
        (Cents(650_000), Cents(170_000), ZERO)
    );
    let allowed: Vec<Cents> = itemized.categories.iter().map(|category| category.allowed).collect();
    // State and local tax 650,000 + 170,000 + 300,000; charity 200,000 less 0.5% of 15,000,000.
    assert_eq!(
        allowed,
        [Cents(1_120_000), Cents(2_400_000), Cents(125_000), ZERO, ZERO]
    );
    assert_eq!(federal.deduction_method, DeductionMethod::Itemized);
    assert_eq!(federal.deduction, Cents(3_645_000));
    assert!(federal.deduction > federal.standard_deduction);
    assert_eq!(federal.taxable_income, Cents(11_355_000));
    Ok(())
}

#[tokio::test]
async fn spouses_filing_separately_itemize_only_their_own_lines() -> Result<()> {
    let (pool, alex) = fixture().await?;
    let sam = create_owner(&pool, "Sam").await?;
    itemizing_pair(&pool, &alex, &sam, FilingStatus::MarriedFilingSeparately).await?;

    let from_alex = estimate(&pool, &alex, 2026).await?.unwrap();
    assert_eq!(deduction_names(&from_alex), [("Alex", "Bank"), ("Alex", "Acme Corp")]);
    let federal = from_alex.computation.unwrap().federal;
    assert_eq!(
        (
            federal.itemized.state_withheld,
            federal.itemized.state_disability_insurance
        ),
        (Cents(400_000), Cents(100_000))
    );
    // 400,000 + 100,000 + 300,000 state and local tax, plus 2,400,000 mortgage interest.
    assert_eq!(federal.deduction, Cents(3_200_000));

    let from_sam = estimate(&pool, &sam, 2026).await?.unwrap();
    assert_eq!(deduction_names(&from_sam), [("Sam", "Savings")]);
    let federal = from_sam.computation.unwrap().federal;
    assert_eq!(federal.deduction_method, DeductionMethod::Itemized);
    // 250,000 + 70,000 state and local tax, plus charity 200,000 less 0.5% of 6,000,000.
    assert_eq!(federal.deduction, Cents(490_000));
    assert!(federal.deduction < federal.standard_deduction);
    assert_eq!(federal.taxable_income, Cents(6_000_000 - 490_000));
    Ok(())
}

#[tokio::test]
async fn a_joint_estimate_floors_state_estimated_payments_on_the_household_sum() -> Result<()> {
    let (pool, alex) = fixture().await?;
    let sam = create_owner(&pool, "Sam").await?;
    itemizing_pair(&pool, &alex, &sam, FilingStatus::MarriedFilingJointly).await?;
    for (owner, amount) in [(&alex, -50_000), (&sam, 30_000)] {
        create_tax_item(
            &pool,
            owner.id,
            CreateTaxItemInput {
                owner_id: String::new().into(),
                year: 2026,
                group: TaxItemGroup::StateEstimatedPayment,
                name: "Savings".to_owned(),
                amount: Cents(amount),
            },
        )
        .await?;
    }

    let computation = estimate(&pool, &alex, 2026).await?.unwrap().computation.unwrap();
    assert_eq!(
        Some(&computation),
        estimate(&pool, &sam, 2026).await?.unwrap().computation.as_ref()
    );
    let itemized = &computation.federal.itemized;
    assert_eq!(itemized.state_estimated_payments, ZERO, "30,000 - 50,000, not 30,000");
    assert_eq!(itemized.categories[0].entered, Cents(1_120_000));
    assert_eq!(computation.state.estimated_payments, Cents(-20_000));
    Ok(())
}

#[tokio::test]
async fn an_unsupported_profile_still_returns_its_method_and_deductions() -> Result<()> {
    let (pool, alex) = fixture().await?;
    profile(&pool, &alex, FilingStatus::Single, "NY").await?;
    set_tax_deduction_method(&pool, alex.id, method_input(2026, DeductionMethod::Itemized)).await?;
    create_tax_deduction(
        &pool,
        alex.id,
        deduction_input(TaxDeductionGroup::MortgageInterest, "Bank", 700_000),
    )
    .await?;

    let estimate = estimate(&pool, &alex, 2026).await?.unwrap();
    assert!(!estimate.supported);
    assert!(estimate.rates.is_none() && estimate.computation.is_none());
    assert_eq!(estimate.profile.deduction_method, DeductionMethod::Itemized);
    assert_eq!(deduction_names(&estimate), [("Alex", "Bank")]);
    Ok(())
}
