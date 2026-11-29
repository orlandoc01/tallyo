use anyhow::{Context, Result};
use sqlx::SqlitePool;

use super::{not_found, profile_for, within_bounds};
use crate::{
    apierror::ApiError,
    database,
    schema::{CreateTaxDividendInput, TaxDividend, UpdateTaxDividendInput},
    taxes::{DividendFields, store},
};

pub(in crate::taxes) const QUALIFIED_EXCEEDS_GROSS: &str = "qualified must not exceed gross";
pub(in crate::taxes) const US_GOVERNMENT_EXCEEDS_GROSS: &str = "usGovernment must not exceed gross";

fn validate(fields: &DividendFields) -> Result<()> {
    within_bounds(&[
        fields.gross,
        fields.qualified,
        fields.us_government,
        fields.foreign_tax_paid,
    ])?;
    anyhow::ensure!(
        fields.qualified <= fields.gross,
        ApiError::bad_input(QUALIFIED_EXCEEDS_GROSS)
    );
    anyhow::ensure!(
        fields.us_government <= fields.gross,
        ApiError::bad_input(US_GOVERNMENT_EXCEEDS_GROSS)
    );
    Ok(())
}

pub async fn create_tax_dividend(
    pool: &SqlitePool,
    owner_id: i64,
    input: CreateTaxDividendInput,
) -> Result<TaxDividend> {
    let fields = DividendFields {
        fund: input.fund,
        institution: input.institution,
        gross: input.gross,
        qualified: input.qualified,
        us_government: input.us_government.unwrap_or_default(),
        foreign_tax_paid: input.foreign_tax_paid.unwrap_or_default(),
    };
    database::with_tx(pool, |tx| {
        Box::pin(async move {
            let profile = profile_for(&mut **tx, owner_id, input.year).await?;
            validate(&fields)?;
            let id = store::create_dividend(&mut **tx, profile.id, &fields).await?;
            store::dividend_by_id(&mut **tx, id).await?.context("dividend vanished")
        })
    })
    .await
}

pub async fn update_tax_dividend(pool: &SqlitePool, id: i64, input: UpdateTaxDividendInput) -> Result<TaxDividend> {
    database::with_tx(pool, |tx| {
        Box::pin(async move {
            let fields = DividendFields::from(
                store::dividend_by_id(&mut **tx, id)
                    .await?
                    .ok_or_else(|| not_found("dividend", id))?,
            )
            .overlay(input);
            validate(&fields)?;
            store::update_dividend(&mut **tx, id, &fields).await?;
            store::dividend_by_id(&mut **tx, id).await?.context("dividend vanished")
        })
    })
    .await
}

pub async fn delete_tax_dividend(pool: &SqlitePool, id: i64) -> Result<bool> {
    store::delete_dividend(pool, id).await
}
