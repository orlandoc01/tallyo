use anyhow::{Context, Result};
use sqlx::SqlitePool;

use super::{not_found, profile_for, within_bounds};
use crate::{
    database,
    schema::{CreateTaxDeductionInput, TaxDeduction, UpdateTaxDeductionInput},
    taxes::{DeductionFields, store},
};

pub async fn create_tax_deduction(
    pool: &SqlitePool,
    owner_id: i64,
    input: CreateTaxDeductionInput,
) -> Result<TaxDeduction> {
    let fields = DeductionFields {
        group: input.group,
        name: input.name,
        amount: input.amount,
    };
    database::with_tx(pool, |tx| {
        Box::pin(async move {
            let profile = profile_for(&mut **tx, owner_id, input.year).await?;
            within_bounds(&[fields.amount])?;
            let id = store::create_deduction(&mut **tx, profile.id, &fields).await?;
            store::deduction_by_id(&mut **tx, id)
                .await?
                .context("tax deduction vanished")
        })
    })
    .await
}

pub async fn update_tax_deduction(pool: &SqlitePool, id: i64, input: UpdateTaxDeductionInput) -> Result<TaxDeduction> {
    database::with_tx(pool, |tx| {
        Box::pin(async move {
            let fields = DeductionFields::from(
                store::deduction_by_id(&mut **tx, id)
                    .await?
                    .ok_or_else(|| not_found("tax deduction", id))?,
            )
            .overlay(input);
            within_bounds(&[fields.amount])?;
            store::update_deduction(&mut **tx, id, &fields).await?;
            store::deduction_by_id(&mut **tx, id)
                .await?
                .context("tax deduction vanished")
        })
    })
    .await
}

pub async fn delete_tax_deduction(pool: &SqlitePool, id: i64) -> Result<bool> {
    store::delete_deduction(pool, id).await
}
