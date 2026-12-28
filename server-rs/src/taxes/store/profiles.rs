use anyhow::{Context, Result};
use sqlx::{Executor, Sqlite};

use super::{affected, profile_key};
use crate::{
    accounts::Owner,
    database::queries,
    schema::{DeductionMethod, FilingStatus, TaxProfile},
};

#[derive(Clone, Copy, Debug)]
pub(in crate::taxes) struct Filing<'a> {
    pub(in crate::taxes) status: FilingStatus,
    pub(in crate::taxes) resident_state: &'a str,
    pub(in crate::taxes) partner_owner_id: Option<i64>,
}

pub(in crate::taxes) async fn upsert_profile(
    executor: impl Executor<'_, Database = Sqlite>,
    owner_id: i64,
    year: i32,
    filing: Filing<'_>,
) -> Result<i64> {
    Ok(queries::upsert_tax_profile(
        executor,
        queries::UpsertTaxProfileParams {
            owner_id,
            year: i64::from(year),
            filing_status: &filing.status.to_string(),
            resident_state: filing.resident_state,
            partner_owner_id: filing.partner_owner_id,
        },
    )
    .await?
    .id)
}

pub async fn profile_by_id(executor: impl Executor<'_, Database = Sqlite>, id: i64) -> Result<Option<TaxProfile>> {
    queries::tax_profile_by_id_opt(executor, queries::TaxProfileByIdParams { id })
        .await?
        .map(|row| profile(row.tax_profiles, row.owner_name, row.partner_name))
        .transpose()
}

pub(in crate::taxes) async fn profile_by_owner_year(
    executor: impl Executor<'_, Database = Sqlite>,
    owner_id: i64,
    year: i32,
) -> Result<Option<TaxProfile>> {
    queries::tax_profile_by_owner_year_opt(
        executor,
        queries::TaxProfileByOwnerYearParams {
            owner_id,
            year: i64::from(year),
        },
    )
    .await?
    .map(|row| profile(row.tax_profiles, row.owner_name, row.partner_name))
    .transpose()
}

pub(in crate::taxes) async fn list_profiles(
    executor: impl Executor<'_, Database = Sqlite>,
    owner_ids: Option<&[i64]>,
) -> Result<Vec<TaxProfile>> {
    queries::list_tax_profiles(executor, queries::ListTaxProfilesParams { owner_ids })
        .await?
        .into_iter()
        .map(|row| profile(row.tax_profiles, row.owner_name, row.partner_name))
        .collect()
}

pub(in crate::taxes) async fn delete_profile(executor: impl Executor<'_, Database = Sqlite>, id: i64) -> Result<bool> {
    affected(queries::delete_tax_profile(executor, queries::DeleteTaxProfileParams { id }).await)
}

pub(in crate::taxes) async fn unpair_partners(
    executor: impl Executor<'_, Database = Sqlite>,
    owner_id: i64,
    new_partner_owner_id: Option<i64>,
    year: Option<i32>,
) -> Result<Vec<i64>> {
    Ok(queries::unpair_tax_profiles(
        executor,
        queries::UnpairTaxProfilesParams {
            owner_id: Some(owner_id),
            new_partner_owner_id,
            year: year.map(i64::from),
        },
    )
    .await?
    .into_iter()
    .map(|row| row.id)
    .collect())
}

pub(in crate::taxes) async fn set_deduction_method(
    executor: impl Executor<'_, Database = Sqlite>,
    id: i64,
    method: DeductionMethod,
) -> Result<()> {
    Ok(queries::set_tax_profile_deduction_method(
        executor,
        queries::SetTaxProfileDeductionMethodParams {
            deduction_method: &method.to_string(),
            id,
        },
    )
    .await?)
}

fn profile(row: queries::TaxProfiles, owner_name: String, partner_name: Option<String>) -> Result<TaxProfile> {
    let (year, filing_status) = profile_key(row.year, &row.filing_status)?;
    Ok(TaxProfile {
        id: row.id,
        owner: Owner {
            id: row.owner_id,
            name: owner_name,
        },
        year,
        filing_status,
        resident_state: row.resident_state,
        partner: row
            .partner_owner_id
            .zip(partner_name)
            .map(|(id, name)| Owner { id, name }),
        deduction_method: row
            .deduction_method
            .parse()
            .with_context(|| format!("tax profile deduction method {:?}", row.deduction_method))?,
        updated_at: row.updated_at.into(),
    })
}
