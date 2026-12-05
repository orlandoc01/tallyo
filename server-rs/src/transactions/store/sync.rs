use anyhow::{Result, anyhow};
use sqlx::SqliteConnection;

use crate::{
    accounts::store::account_by_external_id,
    database::queries,
    transactions::{SyncedTransaction, TransactionSource},
};

use super::{
    auto_categorize::auto_categorization_result_with_plaid_category,
    categories::UNCATEGORIZED_CATEGORY_ID,
    rule_split::template_split,
    splits::{OriginalUpdate, follow_original, split_by_template},
};

pub(crate) async fn upsert_synced_transaction(
    executor: &mut SqliteConnection,
    transaction: &SyncedTransaction,
) -> Result<bool> {
    let account = account_by_external_id(&mut *executor, &transaction.account_id)
        .await?
        .ok_or_else(|| anyhow!("account {} not found", transaction.account_id))?;
    let source = transaction.source.to_string();
    let state = queries::synced_transaction_state_opt(
        &mut *executor,
        queries::SyncedTransactionStateParams {
            external_id: &transaction.external_id,
            source: &source,
        },
    )
    .await?;
    let category = auto_categorization_result_with_plaid_category(
        &mut *executor,
        transaction.merchant_name.as_deref(),
        transaction.original_name.as_deref(),
        transaction.amount,
        account.id,
        transaction.plaid_category.as_deref(),
    )
    .await?;
    let never_split = state
        .as_ref()
        .is_some_and(|state| state.is_reviewed || state.is_split || state.unsplit_by_user);
    let template = match category.split_rule_id {
        Some(rule_id) if !never_split && !transaction.pending => {
            template_split(&mut *executor, rule_id, transaction.amount).await?
        }
        _ => None,
    };
    let result = category_result(state, category, template.is_some());
    let merchant_name = result.merchant_name.as_deref().or(transaction.merchant_name.as_deref());
    let upserted = queries::upsert_synced_transaction(
        &mut *executor,
        queries::UpsertSyncedTransactionParams {
            external_id: &transaction.external_id,
            account_id: account.id,
            amount_cents: transaction.amount,
            datetime: transaction.datetime.into(),
            posted_datetime: transaction.posted_datetime.into(),
            merchant_name,
            original_name: transaction.original_name.as_deref(),
            logo_url: transaction.logo_url.as_deref(),
            category_id: result.category_id,
            is_reviewed: result.is_reviewed,
            plaid_category: transaction.plaid_category.as_deref(),
            raw_provider_json: transaction.raw_provider_json.as_deref(),
            source: &source,
            pending: transaction.pending,
            is_recurring: result.should_be_recurring.unwrap_or(false),
            is_hidden: transaction.hidden_by_account || result.should_hide.unwrap_or(false),
            staged_for_llm: transaction.stage_for_llm && result.staged_for_llm,
            pfc_2_categorized: result.pfc_2_categorized,
            awaiting_split: result.awaiting_split,
        },
    )
    .await?;
    if upserted.is_split {
        follow_original(
            &mut *executor,
            OriginalUpdate {
                id: upserted.id,
                account_id: account.id,
                amount: transaction.amount,
                datetime: transaction.datetime.into(),
                posted_datetime: transaction.posted_datetime.into(),
                original_name: transaction.original_name.as_deref(),
            },
        )
        .await?;
    }
    if !result.tag_ids.is_empty() {
        queries::add_transaction_tags_by_transaction_ids(
            &mut *executor,
            queries::AddTransactionTagsByTransactionIDsParams {
                tag_ids: &result.tag_ids,
                transaction_ids: &[upserted.id],
            },
        )
        .await?;
    }
    if let Some(template) = template {
        let flags = RuleFlags {
            should_hide: result.should_hide,
            should_be_recurring: result.should_be_recurring,
        };
        flags.apply(&mut *executor, upserted.id).await?;
        split_by_template(executor, upserted.id, template).await?;
    }
    Ok(result.new_record)
}

pub(crate) async fn delete_synced_transaction(
    executor: &mut SqliteConnection,
    source: TransactionSource,
    external_id: &str,
) -> Result<()> {
    queries::delete_synced_transaction(
        executor,
        queries::DeleteSyncedTransactionParams {
            source: &source.to_string(),
            external_id,
        },
    )
    .await
    .map(|_| ())
    .map_err(Into::into)
}

// The upsert writes these only on insert; a row that is split on a later sync still needs them.
struct RuleFlags {
    should_hide: Option<bool>,
    should_be_recurring: Option<bool>,
}

impl RuleFlags {
    async fn apply(&self, executor: &mut SqliteConnection, original_id: i64) -> Result<()> {
        let params = queries::UpdateTransactionFieldsByIDsParams {
            set_merchant_name: false,
            merchant_name: None,
            set_notes: false,
            notes: None,
            set_recurring: self.should_be_recurring.is_some(),
            is_recurring: self.should_be_recurring.unwrap_or(false),
            set_hidden: self.should_hide == Some(true),
            is_hidden: true,
            set_category: false,
            category_id: 0,
            ids: &[original_id],
        };
        if params.set_recurring || params.set_hidden {
            queries::update_transaction_fields_by_ids(executor, params).await?;
        }
        Ok(())
    }
}

struct SyncedCategoryResult {
    new_record: bool,
    category_id: i64,
    merchant_name: Option<String>,
    is_reviewed: bool,
    staged_for_llm: bool,
    pfc_2_categorized: bool,
    awaiting_split: bool,
    tag_ids: Vec<i64>,
    should_hide: Option<bool>,
    should_be_recurring: Option<bool>,
}

struct StoredCategory {
    category_id: i64,
    staged_for_llm: bool,
    pfc_2_categorized: bool,
}

fn category_result(
    state: Option<queries::SyncedTransactionStateRow>,
    category: super::auto_categorize::AutoCategoryResult,
    splits: bool,
) -> SyncedCategoryResult {
    match state {
        Some(state) if state.is_reviewed || state.is_split => SyncedCategoryResult {
            new_record: false,
            category_id: state.category_id,
            merchant_name: category.merchant_name,
            is_reviewed: true,
            staged_for_llm: false,
            pfc_2_categorized: false,
            awaiting_split: false,
            tag_ids: Vec::new(),
            should_hide: None,
            should_be_recurring: None,
        },
        state => {
            let split_rule_matched = category.split_rule_id.is_some();
            let stored = state
                .as_ref()
                .filter(|state| split_rule_matched && state.category_id != UNCATEGORIZED_CATEGORY_ID)
                .map_or(
                    StoredCategory {
                        category_id: category.category_id.unwrap_or(UNCATEGORIZED_CATEGORY_ID),
                        staged_for_llm: category.category_id.is_none() || category.from_pfc2,
                        pfc_2_categorized: category.from_pfc2,
                    },
                    |state| StoredCategory {
                        category_id: state.category_id,
                        staged_for_llm: state.staged_for_llm,
                        pfc_2_categorized: state.pfc_2_categorized,
                    },
                );
            SyncedCategoryResult {
                new_record: state.is_none(),
                category_id: stored.category_id,
                merchant_name: category.merchant_name,
                is_reviewed: splits || (!split_rule_matched && category.category_id.is_some()),
                staged_for_llm: stored.staged_for_llm,
                pfc_2_categorized: stored.pfc_2_categorized,
                awaiting_split: split_rule_matched && !splits,
                tag_ids: category.tag_ids,
                should_hide: category.should_hide,
                should_be_recurring: category.should_be_recurring,
            }
        }
    }
}

#[cfg(test)]
mod tests;
