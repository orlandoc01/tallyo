use anyhow::Result;
use sqlx::SqliteConnection;

use crate::{
    database::{Timestamp, queries},
    money::Cents,
};

use super::{super::categories::UNCATEGORIZED_CATEGORY_ID, lookup::part_states};

pub(in super::super) struct OriginalUpdate<'a> {
    pub(in super::super) id: i64,
    pub(in super::super) account_id: i64,
    pub(in super::super) amount: Cents,
    pub(in super::super) datetime: Timestamp,
    pub(in super::super) posted_datetime: Timestamp,
    pub(in super::super) original_name: Option<&'a str>,
}

pub(in super::super) async fn follow_original(
    executor: &mut SqliteConnection,
    original: OriginalUpdate<'_>,
) -> Result<()> {
    queries::copy_original_fields_to_split_parts(
        &mut *executor,
        queries::CopyOriginalFieldsToSplitPartsParams {
            account_id: original.account_id,
            datetime: original.datetime,
            posted_datetime: original.posted_datetime,
            original_name: original.original_name,
            original_id: Some(original.id),
        },
    )
    .await?;
    let parts = part_states(&mut *executor, &[original.id]).await?;
    let allocated = parts
        .iter()
        .filter(|part| !part.is_split_remainder)
        .map(|part| part.amount_cents)
        .sum::<Cents>();
    let remainder = original.amount - allocated;
    match parts.iter().find(|part| part.is_split_remainder) {
        Some(line) if remainder == Cents(0) => {
            queries::delete_transactions_by_ids(executor, queries::DeleteTransactionsByIDsParams { ids: &[line.id] })
                .await?;
        }
        Some(line) if line.amount_cents != remainder => {
            queries::resize_split_remainder(
                executor,
                queries::ResizeSplitRemainderParams {
                    amount_cents: remainder,
                    id: line.id,
                },
            )
            .await?;
        }
        None if remainder != Cents(0) => {
            queries::insert_split_part(
                executor,
                queries::InsertSplitPartParams {
                    split_position: parts.last().map_or(0, |part| part.split_position + 1),
                    is_split_remainder: true,
                    amount_cents: remainder.0,
                    set_merchant_name: false,
                    merchant_name: None,
                    category_id: UNCATEGORIZED_CATEGORY_ID,
                    is_reviewed: false,
                    is_hidden: None,
                    notes: None,
                    original_id: original.id,
                },
            )
            .await?;
        }
        _ => {}
    }
    Ok(())
}
