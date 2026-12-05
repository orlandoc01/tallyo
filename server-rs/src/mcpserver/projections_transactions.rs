use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::Serialize;

use super::projections::encode;
use crate::{
    ids::{Date, GlobalIdType},
    money::Cents,
    schema::{BulkUpdateTransactionsPayload, PageInfo, Transaction, TransactionConnection, TransactionsSummary},
};

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanTransaction {
    pub(super) id: String,
    pub(super) account_id: String,
    pub(super) account_name: String,
    pub(super) amount: Cents,
    pub(super) datetime: DateTime<Utc>,
    pub(super) posted_datetime: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) merchant_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) original_name: Option<String>,
    pub(super) category_id: String,
    pub(super) category_name: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(super) is_recurring: bool,
    pub(super) is_reviewed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) notes: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(super) pending: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(super) is_hidden: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) split_parent_id: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(super) is_split_remainder: bool,
}

// part id to original id
pub(super) type SplitParentIds = HashMap<i64, i64>;

pub(super) fn map_transaction(transaction: Transaction, split_parent_ids: &SplitParentIds) -> LeanTransaction {
    LeanTransaction {
        id: encode(GlobalIdType::Transaction, transaction.id),
        account_id: encode(GlobalIdType::Account, transaction.account.id),
        account_name: transaction.account.name,
        amount: transaction.amount,
        datetime: transaction.datetime,
        posted_datetime: transaction.posted_datetime,
        merchant_name: transaction.merchant_name,
        original_name: transaction.original_name,
        category_id: encode(GlobalIdType::Category, transaction.category.id),
        category_name: transaction.category.name,
        is_recurring: transaction.is_recurring,
        is_reviewed: transaction.is_reviewed,
        notes: transaction.notes,
        pending: transaction.pending,
        is_hidden: transaction.is_hidden,
        split_parent_id: split_parent_ids
            .get(&transaction.id)
            .map(|id| encode(GlobalIdType::Transaction, *id)),
        is_split_remainder: transaction.is_split_remainder,
    }
}

pub(super) fn map_transactions(
    transactions: Vec<Transaction>,
    split_parent_ids: &SplitParentIds,
) -> Vec<LeanTransaction> {
    transactions
        .into_iter()
        .map(|transaction| map_transaction(transaction, split_parent_ids))
        .collect()
}

#[derive(Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanTransactionPayload {
    pub(super) transaction: Option<LeanTransaction>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) split_parts: Vec<LeanTransaction>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanBulkUpdateTransactionsPayload {
    pub(super) updated_count: i32,
    pub(super) transactions: Vec<LeanTransaction>,
}

pub(super) fn map_bulk_update_transactions_payload(
    payload: BulkUpdateTransactionsPayload,
    split_parent_ids: &SplitParentIds,
) -> LeanBulkUpdateTransactionsPayload {
    LeanBulkUpdateTransactionsPayload {
        updated_count: payload.updated_count,
        transactions: map_transactions(payload.transactions, split_parent_ids),
    }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanPageInfo {
    pub(super) has_next_page: bool,
    pub(super) has_previous_page: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) start_cursor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) end_cursor: Option<String>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanTransactionConnection {
    pub(super) items: Vec<LeanTransaction>,
    pub(super) page_info: LeanPageInfo,
    pub(super) total_count: i32,
}

impl From<PageInfo> for LeanPageInfo {
    fn from(page_info: PageInfo) -> Self {
        Self {
            has_next_page: page_info.has_next_page,
            has_previous_page: page_info.has_previous_page,
            start_cursor: page_info.start_cursor,
            end_cursor: page_info.end_cursor,
        }
    }
}

pub(super) fn map_transaction_connection(
    connection: TransactionConnection,
    split_parent_ids: &SplitParentIds,
) -> LeanTransactionConnection {
    LeanTransactionConnection {
        items: connection
            .edges
            .into_iter()
            .map(|edge| map_transaction(edge.node, split_parent_ids))
            .collect(),
        page_info: connection.page_info.into(),
        total_count: connection.total_count,
    }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanTransactionsSummary {
    pub(super) total_count: i32,
    pub(super) total_amount: Cents,
    pub(super) average_amount: Cents,
    pub(super) largest_amount: Cents,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) first_date: Option<Date>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) last_date: Option<Date>,
}

pub(super) fn map_transactions_summary(summary: TransactionsSummary) -> LeanTransactionsSummary {
    LeanTransactionsSummary {
        total_count: summary.total_count,
        total_amount: summary.total_amount,
        average_amount: summary.average_amount,
        largest_amount: summary.largest_amount,
        first_date: summary.first_date,
        last_date: summary.last_date,
    }
}
