use std::collections::HashMap;

use anyhow::Result;
use sqlx::{Executor, Sqlite};

use crate::{
    database::queries,
    schema::{CreditCardDetails, CreditCardDetailsInput},
};

pub const CREDIT_CARD_DETAILS_REQUIRE_CREDIT: &str = "creditCard details are only valid on CREDIT accounts";

pub async fn credit_card_details_by_account_ids(
    executor: impl Executor<'_, Database = Sqlite>,
    account_ids: &[i64],
) -> Result<HashMap<i64, CreditCardDetails>> {
    if account_ids.is_empty() {
        return Ok(HashMap::new());
    }
    queries::credit_card_details_by_account_ids(executor, queries::CreditCardDetailsByAccountIdsParams { account_ids })
        .await
        .map(|rows| rows.into_iter().map(|row| (row.account_id, row.into())).collect())
        .map_err(Into::into)
}

pub(super) async fn replace_credit_card_details(
    executor: impl Executor<'_, Database = Sqlite>,
    account_id: i64,
    input: CreditCardDetailsInput,
) -> Result<()> {
    queries::upsert_credit_card_details(
        executor,
        queries::UpsertCreditCardDetailsParams {
            account_id,
            credit_limit_cents: input.credit_limit,
            annual_fee_cents: input.annual_fee,
            annual_fee_date: input.annual_fee_date,
            is_business: input.is_business.unwrap_or(false),
        },
    )
    .await
    .map_err(Into::into)
}

pub(super) async fn delete_credit_card_details(
    executor: impl Executor<'_, Database = Sqlite>,
    account_id: i64,
) -> Result<()> {
    queries::delete_credit_card_details(executor, queries::DeleteCreditCardDetailsParams { account_id })
        .await
        .map_err(Into::into)
}

#[cfg(test)]
mod tests;
