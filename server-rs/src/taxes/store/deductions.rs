use anyhow::{Context, Result};
use sqlx::{Executor, Sqlite};

use super::affected;
use crate::{accounts::Owner, database::queries, schema::TaxDeduction, taxes::DeductionFields};

pub(in crate::taxes) async fn create_deduction(
    executor: impl Executor<'_, Database = Sqlite>,
    profile_id: i64,
    fields: &DeductionFields,
) -> Result<i64> {
    Ok(queries::create_tax_deduction(
        executor,
        queries::CreateTaxDeductionParams {
            profile_id,
            deduction_group: &fields.group.to_string(),
            name: &fields.name,
            amount_cents: fields.amount,
        },
    )
    .await?
    .id)
}

pub(in crate::taxes) async fn update_deduction(
    executor: impl Executor<'_, Database = Sqlite>,
    id: i64,
    fields: &DeductionFields,
) -> Result<()> {
    Ok(queries::update_tax_deduction(
        executor,
        queries::UpdateTaxDeductionParams {
            deduction_group: &fields.group.to_string(),
            name: &fields.name,
            amount_cents: fields.amount,
            id,
        },
    )
    .await?)
}

pub async fn deduction_by_id(executor: impl Executor<'_, Database = Sqlite>, id: i64) -> Result<Option<TaxDeduction>> {
    queries::tax_deduction_by_id_opt(executor, queries::TaxDeductionByIdParams { id })
        .await?
        .map(|row| {
            deduction(
                row.tax_deductions,
                Owner {
                    id: row.owner_id,
                    name: row.owner_name,
                },
            )
        })
        .transpose()
}

pub(in crate::taxes) async fn list_deductions(
    executor: impl Executor<'_, Database = Sqlite>,
    profile_id: i64,
    owner: &Owner,
) -> Result<Vec<TaxDeduction>> {
    queries::list_tax_deductions(executor, queries::ListTaxDeductionsParams { profile_id })
        .await?
        .into_iter()
        .map(|row| deduction(row.tax_deductions, owner.clone()))
        .collect()
}

pub(in crate::taxes) async fn delete_deduction(
    executor: impl Executor<'_, Database = Sqlite>,
    id: i64,
) -> Result<bool> {
    affected(queries::delete_tax_deduction(executor, queries::DeleteTaxDeductionParams { id }).await)
}

fn deduction(row: queries::TaxDeductions, owner: Owner) -> Result<TaxDeduction> {
    Ok(TaxDeduction {
        id: row.id,
        owner,
        group: row
            .deduction_group
            .parse()
            .with_context(|| format!("tax deduction group {:?}", row.deduction_group))?,
        name: row.name,
        amount: row.amount_cents,
        updated_at: row.updated_at.into(),
    })
}

impl From<TaxDeduction> for DeductionFields {
    fn from(deduction: TaxDeduction) -> Self {
        Self {
            group: deduction.group,
            name: deduction.name,
            amount: deduction.amount,
        }
    }
}
