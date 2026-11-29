use anyhow::{Context, Result};
use sqlx::{Executor, Sqlite, SqlitePool};

use super::{not_found, profile_for, within_bounds};
use crate::{
    apierror::ApiError,
    database,
    money::Cents,
    schema::{CreateTaxPayStubInput, TaxPayStub, TaxProfile, UpdateTaxPayStubInput},
    taxes::{PayStubFields, federal_rates, state_rates, store},
};

pub(in crate::taxes) const PRE_TAX_EXCEEDS_WAGES: &str = "k401Deferrals plus otherPreTax must not exceed medicareWages";

fn validate(fields: &PayStubFields) -> Result<()> {
    within_bounds(&[
        fields.medicare_wages,
        fields.k401_deferrals,
        fields.other_pre_tax,
        fields.hsa_contributions,
        fields.social_security_wages,
        fields.federal_withheld,
        fields.social_security_withheld,
        fields.medicare_withheld,
        fields.state_withheld,
        fields.sdi_withheld,
    ])?;
    anyhow::ensure!(
        fields.k401_deferrals + fields.other_pre_tax <= fields.medicare_wages,
        ApiError::bad_input(PRE_TAX_EXCEEDS_WAGES)
    );
    Ok(())
}

fn no_federal_table(profile: &TaxProfile) -> ApiError {
    ApiError::bad_input(format!(
        "no federal rate table for {} {}; supply socialSecurityWithheld and medicareWithheld",
        profile.year, profile.filing_status
    ))
}

fn default_sdi_withheld(profile: &TaxProfile, wages: Cents) -> Cents {
    state_rates(profile.year, profile.filing_status, &profile.resident_state)
        .map_or(Cents(0), |state| wages.scaled(state.sdi_rate))
}

fn fields_with_defaults(profile: &TaxProfile, input: CreateTaxPayStubInput) -> Result<PayStubFields> {
    let federal = federal_rates(profile.year, profile.filing_status);
    let social_security_wages = input.social_security_wages.unwrap_or(input.medicare_wages);
    Ok(PayStubFields {
        employer: input.employer,
        medicare_wages: input.medicare_wages,
        k401_deferrals: input.k401_deferrals.unwrap_or_default(),
        other_pre_tax: input.other_pre_tax.unwrap_or_default(),
        hsa_contributions: input.hsa_contributions.unwrap_or_default(),
        social_security_wages,
        federal_withheld: input.federal_withheld,
        social_security_withheld: input
            .social_security_withheld
            .or_else(|| Some(federal?.social_security_tax(social_security_wages)))
            .ok_or_else(|| no_federal_table(profile))?,
        medicare_withheld: input
            .medicare_withheld
            .or_else(|| Some(federal?.medicare_tax(input.medicare_wages)))
            .ok_or_else(|| no_federal_table(profile))?,
        state_withheld: input.state_withheld,
        sdi_withheld: input
            .sdi_withheld
            .unwrap_or_else(|| default_sdi_withheld(profile, input.medicare_wages)),
    })
}

async fn load(executor: impl Executor<'_, Database = Sqlite>, id: i64) -> Result<Option<TaxPayStub>> {
    Ok(store::pay_stub_by_id(executor, id).await?.map(|stored| {
        store::pay_stub(
            stored.row,
            stored.owner,
            federal_rates(stored.year, stored.filing_status),
        )
    }))
}

pub async fn pay_stub_by_id(pool: &SqlitePool, id: i64) -> Result<Option<TaxPayStub>> {
    load(pool, id).await
}

pub async fn create_tax_pay_stub(pool: &SqlitePool, owner_id: i64, input: CreateTaxPayStubInput) -> Result<TaxPayStub> {
    database::with_tx(pool, |tx| {
        Box::pin(async move {
            let profile = profile_for(&mut **tx, owner_id, input.year).await?;
            let fields = fields_with_defaults(&profile, input)?;
            validate(&fields)?;
            let id = store::create_pay_stub(&mut **tx, profile.id, &fields).await?;
            load(&mut **tx, id).await?.context("pay stub vanished")
        })
    })
    .await
}

pub async fn update_tax_pay_stub(pool: &SqlitePool, id: i64, input: UpdateTaxPayStubInput) -> Result<TaxPayStub> {
    database::with_tx(pool, |tx| {
        Box::pin(async move {
            let stored = store::pay_stub_by_id(&mut **tx, id)
                .await?
                .ok_or_else(|| not_found("pay stub", id))?;
            let fields = PayStubFields::from(stored.row).overlay(input);
            validate(&fields)?;
            store::update_pay_stub(&mut **tx, id, &fields).await?;
            load(&mut **tx, id).await?.context("pay stub vanished")
        })
    })
    .await
}

pub async fn delete_tax_pay_stub(pool: &SqlitePool, id: i64) -> Result<bool> {
    store::delete_pay_stub(pool, id).await
}
