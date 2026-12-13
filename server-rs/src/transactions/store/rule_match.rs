use anyhow::Result;
use chrono::{DateTime, Utc};
use sqlx::SqlitePool;

use crate::{
    database::queries,
    ids::GlobalIdType,
    schema::{RuleMatchInput, RuleMatchPreview},
};

use super::{
    query::{local_ids, normalized_lower, option_slice},
    transaction_targets::transactions_by_ids,
};

pub async fn rule_match_preview(
    pool: &SqlitePool,
    input: &RuleMatchInput,
    cutoff: DateTime<Utc>,
) -> Result<RuleMatchPreview> {
    let account_ids = local_ids(input.account_ids.as_deref(), GlobalIdType::Account)?;
    let merchant_pattern = normalized_lower(input.merchant_pattern.as_deref());
    let original_pattern = normalized_lower(input.original_pattern.as_deref());
    if merchant_pattern.is_none() && original_pattern.is_none() {
        return Ok(RuleMatchPreview::default());
    }
    let rows = queries::rule_match_preview_transactions(
        pool,
        queries::RuleMatchPreviewTransactionsParams {
            merchant_pattern: merchant_pattern.as_deref(),
            original_pattern: original_pattern.as_deref(),
            amount_min: input.amount_min.map(|amount| amount.0),
            amount_max: input.amount_max.map(|amount| amount.0),
            cutoff: cutoff.into(),
            account_ids: option_slice(&account_ids),
        },
    )
    .await?;
    let total_count = rows.first().map_or(0, |row| row.total_count);
    let ids = rows.iter().map(|row| row.id).collect::<Vec<_>>();
    Ok(RuleMatchPreview {
        total_count: i32::try_from(total_count)?,
        transactions: transactions_by_ids(pool, &ids).await?,
    })
}

#[cfg(test)]
mod tests;
