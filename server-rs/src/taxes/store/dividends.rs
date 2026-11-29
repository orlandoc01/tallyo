use anyhow::Result;
use sqlx::{Executor, Sqlite};

use super::affected;
use crate::{accounts::Owner, database::queries, schema::TaxDividend, taxes::DividendFields};

pub(in crate::taxes) async fn create_dividend(
    executor: impl Executor<'_, Database = Sqlite>,
    profile_id: i64,
    fields: &DividendFields,
) -> Result<i64> {
    queries::create_tax_dividend(
        executor,
        queries::CreateTaxDividendParams {
            profile_id,
            fund: &fields.fund,
            institution: fields.institution.as_deref(),
            gross_cents: fields.gross,
            qualified_cents: fields.qualified,
            us_government_cents: fields.us_government,
            foreign_tax_paid_cents: fields.foreign_tax_paid,
        },
    )
    .await
    .map(|row| row.id)
    .map_err(Into::into)
}

pub(in crate::taxes) async fn update_dividend(
    executor: impl Executor<'_, Database = Sqlite>,
    id: i64,
    fields: &DividendFields,
) -> Result<()> {
    queries::update_tax_dividend(
        executor,
        queries::UpdateTaxDividendParams {
            fund: &fields.fund,
            institution: fields.institution.as_deref(),
            gross_cents: fields.gross,
            qualified_cents: fields.qualified,
            us_government_cents: fields.us_government,
            foreign_tax_paid_cents: fields.foreign_tax_paid,
            id,
        },
    )
    .await
    .map_err(Into::into)
}

pub async fn dividend_by_id(executor: impl Executor<'_, Database = Sqlite>, id: i64) -> Result<Option<TaxDividend>> {
    Ok(
        queries::tax_dividend_by_id_opt(executor, queries::TaxDividendByIdParams { id })
            .await?
            .map(|row| {
                dividend(
                    row.tax_dividends,
                    Owner {
                        id: row.owner_id,
                        name: row.owner_name,
                    },
                )
            }),
    )
}

pub(in crate::taxes) async fn list_dividends(
    executor: impl Executor<'_, Database = Sqlite>,
    profile_id: i64,
    owner: &Owner,
) -> Result<Vec<TaxDividend>> {
    Ok(
        queries::list_tax_dividends(executor, queries::ListTaxDividendsParams { profile_id })
            .await?
            .into_iter()
            .map(|row| dividend(row.tax_dividends, owner.clone()))
            .collect(),
    )
}

pub(in crate::taxes) async fn delete_dividend(executor: impl Executor<'_, Database = Sqlite>, id: i64) -> Result<bool> {
    affected(queries::delete_tax_dividend(executor, queries::DeleteTaxDividendParams { id }).await)
}

fn dividend(row: queries::TaxDividends, owner: Owner) -> TaxDividend {
    TaxDividend {
        id: row.id,
        owner,
        fund: row.fund,
        institution: row.institution,
        gross: row.gross_cents,
        qualified: row.qualified_cents,
        non_qualified: row.gross_cents - row.qualified_cents,
        us_government: row.us_government_cents,
        foreign_tax_paid: row.foreign_tax_paid_cents,
        updated_at: row.updated_at.into(),
    }
}

impl From<TaxDividend> for DividendFields {
    fn from(dividend: TaxDividend) -> Self {
        Self {
            fund: dividend.fund,
            institution: dividend.institution,
            gross: dividend.gross,
            qualified: dividend.qualified,
            us_government: dividend.us_government,
            foreign_tax_paid: dividend.foreign_tax_paid,
        }
    }
}
