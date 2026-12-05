mod lookup;
mod remainder;
mod template;
#[cfg(test)]
mod tests;

use std::collections::HashSet;

use anyhow::{Result, ensure};
use sqlx::{Executor, Sqlite, SqliteConnection, SqlitePool};

use crate::{
    apierror::ApiError,
    database::{self, queries},
    ids::GlobalIdType,
    money::Cents,
    schema::SplitPartInput,
    transactions::Transaction,
};

use super::{
    categories::{UNCATEGORIZED_CATEGORY_ID, ensure_categories_exist},
    query::{local_id, local_ids},
    transaction_updates::{replace_transaction_tags, trimmed},
    transactions::{TRANSACTION_NOT_FOUND, transaction_by_id},
};

pub(super) use lookup::{ensure_not_split_original, ensure_not_split_part, ids_without};
use lookup::{part_states, split_states};
pub use lookup::{split_parent_ids, split_parents_by_part_ids, split_parts_by_original_ids};
pub(super) use remainder::{OriginalUpdate, follow_original};
pub(super) use template::split_by_template;

pub(crate) const SPLIT_PART_TARGET: &str = "a part of a split cannot be split";
pub(crate) const SPLIT_PENDING: &str = "a pending transaction cannot be split";
pub(crate) const SPLIT_TOO_FEW_PARTS: &str = "a split needs at least two parts";
pub(crate) const SPLIT_ZERO_PART: &str = "a split part cannot be zero";
pub(crate) const SPLIT_SUM_MISMATCH: &str = "split parts must sum to the transaction amount";
pub(crate) const SPLIT_UNCATEGORIZED_PART: &str = "a split part needs a category";
pub(crate) const SPLIT_FOREIGN_PART: &str = "split part does not belong to this transaction";
pub(crate) const SPLIT_REPEATED_PART: &str = "split part is listed more than once";
pub(crate) const NOT_SPLIT: &str = "transaction is not split";
pub(crate) const EDIT_SPLIT_ORIGINAL: &str = "a split transaction cannot be edited; edit its parts";
pub(crate) const DELETE_SPLIT_PART: &str = "a split part cannot be deleted; edit or remove the split";

struct PartDraft {
    id: Option<i64>,
    amount: Cents,
    category_id: i64,
    merchant_name: Option<Option<String>>,
    notes: Option<Option<String>>,
    tag_ids: Option<Vec<i64>>,
    added_tag_ids: Vec<i64>,
    is_hidden: Option<bool>,
}

impl TryFrom<&SplitPartInput> for PartDraft {
    type Error = anyhow::Error;

    fn try_from(input: &SplitPartInput) -> Result<Self> {
        let category_id = local_id(&input.category_id, GlobalIdType::Category)?;
        ensure!(
            category_id != UNCATEGORIZED_CATEGORY_ID,
            ApiError::bad_input(SPLIT_UNCATEGORIZED_PART)
        );
        ensure!(input.amount != Cents(0), ApiError::bad_input(SPLIT_ZERO_PART));
        Ok(Self {
            id: input
                .id
                .as_ref()
                .map(|id| local_id(id, GlobalIdType::Transaction))
                .transpose()?,
            amount: input.amount,
            category_id,
            merchant_name: input.merchant_name.as_deref().map(trimmed),
            notes: input.notes.as_deref().map(trimmed),
            tag_ids: input
                .tag_ids
                .as_deref()
                .map(|tag_ids| local_ids(Some(tag_ids), GlobalIdType::Tag))
                .transpose()?,
            added_tag_ids: Vec::new(),
            is_hidden: input.is_hidden,
        })
    }
}

impl PartDraft {
    async fn save(&self, executor: &mut SqliteConnection, original_id: i64, split_position: i64) -> Result<()> {
        let merchant_name = self.merchant_name.as_ref().and_then(|name| name.as_deref());
        let notes = self.notes.as_ref().and_then(|notes| notes.as_deref());
        let part_id = match self.id {
            Some(id) => {
                queries::update_split_part(
                    &mut *executor,
                    queries::UpdateSplitPartParams {
                        amount_cents: self.amount,
                        category_id: self.category_id,
                        split_position,
                        set_merchant_name: self.merchant_name.is_some(),
                        merchant_name,
                        set_notes: self.notes.is_some(),
                        notes,
                        is_hidden: self.is_hidden,
                        id,
                        original_id: Some(original_id),
                    },
                )
                .await?;
                id
            }
            None => {
                queries::insert_split_part(
                    &mut *executor,
                    queries::InsertSplitPartParams {
                        split_position,
                        is_split_remainder: false,
                        amount_cents: self.amount.0,
                        set_merchant_name: self.merchant_name.is_some(),
                        merchant_name,
                        category_id: self.category_id,
                        is_reviewed: true,
                        is_hidden: self.is_hidden,
                        notes,
                        original_id,
                    },
                )
                .await?
                .id
            }
        };
        match (&self.tag_ids, self.id) {
            (Some(tag_ids), _) => replace_transaction_tags(executor, &[part_id], tag_ids).await?,
            (None, Some(_)) => {}
            (None, None) => {
                queries::copy_original_tags_to_split_part(
                    &mut *executor,
                    queries::CopyOriginalTagsToSplitPartParams { part_id },
                )
                .await?;
            }
        }
        if !self.added_tag_ids.is_empty() {
            queries::add_transaction_tags_by_transaction_ids(
                executor,
                queries::AddTransactionTagsByTransactionIDsParams {
                    tag_ids: &self.added_tag_ids,
                    transaction_ids: &[part_id],
                },
            )
            .await?;
        }
        Ok(())
    }
}

pub async fn split_transaction(pool: &SqlitePool, original_id: i64, parts: &[SplitPartInput]) -> Result<Transaction> {
    ensure!(parts.len() >= 2, ApiError::bad_input(SPLIT_TOO_FEW_PARTS));
    let drafts = parts.iter().map(PartDraft::try_from).collect::<Result<Vec<_>>>()?;
    database::with_tx(pool, |transaction| {
        Box::pin(async move { save_split(transaction, original_id, &drafts).await })
    })
    .await?;
    stored_transaction(pool, original_id).await
}

async fn save_split(executor: &mut SqliteConnection, original_id: i64, drafts: &[PartDraft]) -> Result<()> {
    let original = split_state(&mut *executor, original_id).await?;
    ensure!(original.parent_id.is_none(), ApiError::bad_input(SPLIT_PART_TARGET));
    ensure!(!original.pending, ApiError::bad_input(SPLIT_PENDING));
    let total = drafts
        .iter()
        .try_fold(0_i64, |total, draft| total.checked_add(draft.amount.0));
    ensure!(
        total == Some(original.amount_cents.0),
        ApiError::bad_input(SPLIT_SUM_MISMATCH)
    );
    let existing = part_states(&mut *executor, &[original_id])
        .await?
        .into_iter()
        .map(|part| part.id)
        .collect::<HashSet<_>>();
    let kept = drafts
        .iter()
        .filter_map(|draft| draft.id)
        .try_fold(HashSet::new(), |mut kept, id| {
            ensure!(existing.contains(&id), ApiError::bad_input(SPLIT_FOREIGN_PART));
            ensure!(kept.insert(id), ApiError::bad_input(SPLIT_REPEATED_PART));
            Ok(kept)
        })?;
    ensure_categories_exist(&mut *executor, drafts.iter().map(|draft| draft.category_id)).await?;
    let removed = existing.difference(&kept).copied().collect::<Vec<_>>();
    if !removed.is_empty() {
        queries::delete_transactions_by_ids(&mut *executor, queries::DeleteTransactionsByIDsParams { ids: &removed })
            .await?;
    }
    for (split_position, draft) in drafts.iter().enumerate() {
        draft.save(executor, original_id, split_position as i64).await?;
    }
    queries::mark_transaction_split(executor, queries::MarkTransactionSplitParams { id: original_id })
        .await
        .map_err(Into::into)
}

pub async fn unsplit_transaction(pool: &SqlitePool, original_id: i64) -> Result<Transaction> {
    database::with_tx(pool, |transaction| {
        Box::pin(async move {
            let original = split_state(&mut **transaction, original_id).await?;
            ensure!(original.is_split, ApiError::bad_input(NOT_SPLIT));
            queries::delete_split_parts(
                &mut **transaction,
                queries::DeleteSplitPartsParams {
                    original_id: Some(original_id),
                },
            )
            .await?;
            queries::restore_unsplit_transaction(
                &mut **transaction,
                queries::RestoreUnsplitTransactionParams { id: original_id },
            )
            .await
            .map_err(Into::into)
        })
    })
    .await?;
    stored_transaction(pool, original_id).await
}

async fn split_state(executor: impl Executor<'_, Database = Sqlite>, id: i64) -> Result<queries::SplitStatesRow> {
    split_states(executor, &[id])
        .await?
        .pop()
        .ok_or_else(|| ApiError::bad_input(TRANSACTION_NOT_FOUND).into())
}

async fn stored_transaction(pool: &SqlitePool, id: i64) -> Result<Transaction> {
    transaction_by_id(pool, id)
        .await?
        .ok_or_else(|| ApiError::bad_input(TRANSACTION_NOT_FOUND).into())
}
