use anyhow::Result;
use sqlx::{Executor, Sqlite};

use super::{affected, profile_key};
use crate::{
    accounts::Owner,
    database::queries,
    schema::{FederalTaxRates, FilingStatus, TaxPayStub},
    taxes::{PayStubFields, rates::capped_k401},
};

pub(in crate::taxes) struct StoredPayStub {
    pub(in crate::taxes) row: queries::TaxPayStubs,
    pub(in crate::taxes) owner: Owner,
    pub(in crate::taxes) year: i32,
    pub(in crate::taxes) filing_status: FilingStatus,
}

pub(in crate::taxes) async fn create_pay_stub(
    executor: impl Executor<'_, Database = Sqlite>,
    profile_id: i64,
    fields: &PayStubFields,
) -> Result<i64> {
    queries::create_tax_pay_stub(
        executor,
        queries::CreateTaxPayStubParams {
            profile_id,
            employer: &fields.employer,
            medicare_wages_cents: fields.medicare_wages,
            k_401_deferrals_cents: fields.k401_deferrals,
            other_pre_tax_cents: fields.other_pre_tax,
            social_security_wages_cents: fields.social_security_wages,
            federal_withheld_cents: fields.federal_withheld,
            social_security_withheld_cents: fields.social_security_withheld,
            medicare_withheld_cents: fields.medicare_withheld,
            state_withheld_cents: fields.state_withheld,
            sdi_withheld_cents: fields.sdi_withheld,
            hsa_contributions_cents: fields.hsa_contributions,
        },
    )
    .await
    .map(|row| row.id)
    .map_err(Into::into)
}

pub(in crate::taxes) async fn update_pay_stub(
    executor: impl Executor<'_, Database = Sqlite>,
    id: i64,
    fields: &PayStubFields,
) -> Result<()> {
    queries::update_tax_pay_stub(
        executor,
        queries::UpdateTaxPayStubParams {
            employer: &fields.employer,
            medicare_wages_cents: fields.medicare_wages,
            k_401_deferrals_cents: fields.k401_deferrals,
            other_pre_tax_cents: fields.other_pre_tax,
            social_security_wages_cents: fields.social_security_wages,
            federal_withheld_cents: fields.federal_withheld,
            social_security_withheld_cents: fields.social_security_withheld,
            medicare_withheld_cents: fields.medicare_withheld,
            state_withheld_cents: fields.state_withheld,
            sdi_withheld_cents: fields.sdi_withheld,
            hsa_contributions_cents: fields.hsa_contributions,
            id,
        },
    )
    .await
    .map_err(Into::into)
}

pub(in crate::taxes) async fn pay_stub_by_id(
    executor: impl Executor<'_, Database = Sqlite>,
    id: i64,
) -> Result<Option<StoredPayStub>> {
    queries::tax_pay_stub_by_id_opt(executor, queries::TaxPayStubByIdParams { id })
        .await?
        .map(|row| {
            let (year, filing_status) = profile_key(row.year, &row.filing_status)?;
            Ok(StoredPayStub {
                row: row.tax_pay_stubs,
                owner: Owner {
                    id: row.owner_id,
                    name: row.owner_name,
                },
                year,
                filing_status,
            })
        })
        .transpose()
}

pub(in crate::taxes) async fn list_pay_stubs(
    executor: impl Executor<'_, Database = Sqlite>,
    profile_id: i64,
) -> Result<Vec<queries::TaxPayStubs>> {
    queries::list_tax_pay_stubs(executor, queries::ListTaxPayStubsParams { profile_id })
        .await
        .map(|rows| rows.into_iter().map(|row| row.tax_pay_stubs).collect())
        .map_err(Into::into)
}

pub(in crate::taxes) async fn delete_pay_stub(executor: impl Executor<'_, Database = Sqlite>, id: i64) -> Result<bool> {
    affected(queries::delete_tax_pay_stub(executor, queries::DeleteTaxPayStubParams { id }).await)
}

pub(in crate::taxes) fn pay_stub(
    row: queries::TaxPayStubs,
    owner: Owner,
    federal: Option<&FederalTaxRates>,
) -> TaxPayStub {
    TaxPayStub {
        id: row.id,
        owner,
        employer: row.employer,
        medicare_wages: row.medicare_wages_cents,
        taxable_wages: row.medicare_wages_cents
            - capped_k401(federal, row.k_401_deferrals_cents)
            - row.other_pre_tax_cents,
        k401_deferrals: row.k_401_deferrals_cents,
        other_pre_tax: row.other_pre_tax_cents,
        hsa_contributions: row.hsa_contributions_cents,
        social_security_wages: row.social_security_wages_cents,
        federal_withheld: row.federal_withheld_cents,
        social_security_withheld: row.social_security_withheld_cents,
        medicare_withheld: row.medicare_withheld_cents,
        state_withheld: row.state_withheld_cents,
        sdi_withheld: row.sdi_withheld_cents,
        updated_at: row.updated_at.into(),
    }
}

impl From<queries::TaxPayStubs> for PayStubFields {
    fn from(row: queries::TaxPayStubs) -> Self {
        Self {
            employer: row.employer,
            medicare_wages: row.medicare_wages_cents,
            k401_deferrals: row.k_401_deferrals_cents,
            other_pre_tax: row.other_pre_tax_cents,
            hsa_contributions: row.hsa_contributions_cents,
            social_security_wages: row.social_security_wages_cents,
            federal_withheld: row.federal_withheld_cents,
            social_security_withheld: row.social_security_withheld_cents,
            medicare_withheld: row.medicare_withheld_cents,
            state_withheld: row.state_withheld_cents,
            sdi_withheld: row.sdi_withheld_cents,
        }
    }
}
