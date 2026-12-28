mod calc;
mod deduction_method;
mod deductions;
mod dividends;
mod estimate;
mod filing_status;
mod itemized;
mod itemized_credit;
mod itemized_estimate;
mod items;
mod pairing;
mod pay_stubs;
mod profiles;
mod rate_tables;
mod social_security;

use anyhow::Result;
use chrono::{DateTime, Utc};
use sqlx::SqlitePool;

use super::{ZERO, rates, set_tax_profile, tax_estimate};
use crate::{
    accounts::Owner,
    database::dbtest,
    money::Cents,
    schema::{
        CreateTaxDeductionInput, CreateTaxPayStubInput, DeductionMethod, FilingStatus, SetTaxDeductionMethodInput,
        SetTaxProfileInput, TaxDeduction, TaxDeductionGroup, TaxDividend, TaxEstimate, TaxItem, TaxItemGroup,
        TaxPayStub, TaxProfile, TaxRates,
    },
    testutil::store::create_owner,
};

const BACKDATED: &str = "2020-01-01T00:00:00Z";

fn stub(medicare_wages: i64, k401: i64, withheld: [i64; 5]) -> TaxPayStub {
    let [federal, social_security, medicare, state, sdi] = withheld.map(Cents);
    TaxPayStub {
        id: 0,
        owner: Owner::default(),
        employer: String::new(),
        medicare_wages: Cents(medicare_wages),
        taxable_wages: ZERO,
        k401_deferrals: Cents(k401),
        other_pre_tax: ZERO,
        hsa_contributions: ZERO,
        social_security_wages: Cents(medicare_wages),
        federal_withheld: federal,
        social_security_withheld: social_security,
        medicare_withheld: medicare,
        state_withheld: state,
        sdi_withheld: sdi,
        updated_at: DateTime::<Utc>::default(),
    }
}

fn dividend(gross: i64, qualified: i64, us_government: i64, foreign_tax_paid: i64) -> TaxDividend {
    TaxDividend {
        id: 0,
        owner: Owner::default(),
        fund: String::new(),
        institution: None,
        gross: Cents(gross),
        qualified: Cents(qualified),
        non_qualified: Cents(gross - qualified),
        us_government: Cents(us_government),
        foreign_tax_paid: Cents(foreign_tax_paid),
        updated_at: DateTime::<Utc>::default(),
    }
}

fn item(group: TaxItemGroup, amount: i64) -> TaxItem {
    TaxItem {
        id: 0,
        owner: Owner::default(),
        group,
        name: String::new(),
        amount: Cents(amount),
        updated_at: DateTime::<Utc>::default(),
    }
}

fn deduction(group: TaxDeductionGroup, amount: i64) -> TaxDeduction {
    TaxDeduction {
        id: 0,
        owner: Owner::default(),
        group,
        name: String::new(),
        amount: Cents(amount),
        updated_at: DateTime::<Utc>::default(),
    }
}

fn ca_2026() -> TaxRates {
    rates(2026, FilingStatus::Single, "CA").unwrap()
}

async fn fixture() -> Result<(SqlitePool, Owner)> {
    let pool = dbtest::open().await?;
    let owner = create_owner(&pool, "Alex").await?;
    Ok((pool, owner))
}

fn profile_input(year: i32, filing_status: FilingStatus, state: &str) -> SetTaxProfileInput {
    SetTaxProfileInput {
        owner_id: String::new().into(),
        year,
        filing_status,
        resident_state: state.to_owned(),
        partner_owner_id: None,
    }
}

async fn set_profile(pool: &SqlitePool, owner_id: i64, input: SetTaxProfileInput) -> Result<TaxProfile> {
    Ok(set_tax_profile(pool, owner_id, None, input).await?.profile)
}

async fn profile(pool: &SqlitePool, owner: &Owner, filing_status: FilingStatus, state: &str) -> Result<TaxProfile> {
    set_profile(pool, owner.id, profile_input(2026, filing_status, state)).await
}

async fn ca_profile(pool: &SqlitePool, owner: &Owner) -> Result<TaxProfile> {
    profile(pool, owner, FilingStatus::Single, "CA").await
}

fn method_input(year: i32, method: DeductionMethod) -> SetTaxDeductionMethodInput {
    SetTaxDeductionMethodInput {
        owner_id: String::new().into(),
        year,
        method,
    }
}

fn deduction_input(group: TaxDeductionGroup, name: &str, amount: i64) -> CreateTaxDeductionInput {
    CreateTaxDeductionInput {
        owner_id: String::new().into(),
        year: 2026,
        group,
        name: name.to_owned(),
        amount: Cents(amount),
    }
}

fn pay_stub_input(year: i32) -> CreateTaxPayStubInput {
    CreateTaxPayStubInput {
        owner_id: String::new().into(),
        year,
        employer: "Acme Corp".to_owned(),
        medicare_wages: Cents(7_654_321),
        federal_withheld: Cents(1_234_567),
        state_withheld: Cents(382_716),
        k401_deferrals: None,
        other_pre_tax: None,
        hsa_contributions: None,
        social_security_wages: None,
        social_security_withheld: None,
        medicare_withheld: None,
        sdi_withheld: None,
    }
}

async fn estimate(pool: &SqlitePool, owner: &Owner, year: i32) -> Result<Option<TaxEstimate>> {
    tax_estimate(pool, owner.id, year).await
}

async fn backdate(pool: &SqlitePool, table: &str, id: i64) -> Result<()> {
    sqlx::query(&format!("UPDATE {table} SET updated_at = '{BACKDATED}' WHERE id = ?"))
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

fn backdated() -> DateTime<Utc> {
    BACKDATED.parse().unwrap()
}

fn message(error: anyhow::Error) -> String {
    error.to_string()
}
