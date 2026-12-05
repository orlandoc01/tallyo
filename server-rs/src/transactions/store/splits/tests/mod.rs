mod csv;
mod csv_round_trip;
mod guards;
mod mutations;
mod paging;
mod parts;
mod races;
mod readers;
mod remainder;
mod sorting;
mod sync;

use anyhow::Result;
use sqlx::SqlitePool;

use super::{
    super::{
        import::{SPLIT_PART_AMOUNT_CHANGED, SPLIT_PART_NOT_FOUND},
        llm_store, recurring_write,
        transactions::TRANSACTION_NOT_FOUND,
        *,
    },
    DELETE_SPLIT_PART, EDIT_SPLIT_ORIGINAL, NOT_SPLIT, OriginalUpdate, SPLIT_FOREIGN_PART, SPLIT_PART_TARGET,
    SPLIT_PENDING, SPLIT_REPEATED_PART, SPLIT_SUM_MISMATCH, SPLIT_TOO_FEW_PARTS, SPLIT_UNCATEGORIZED_PART,
    SPLIT_ZERO_PART, follow_original,
};
use crate::{
    database::queries,
    ids::{GlobalId, GlobalIdType},
    money::Cents,
    schema::{CategoryKind, CreateRuleInput, SplitPartInput, TransactionUpdates, TransactionsFilter},
    testutil::{
        store::{create_owner, seed_plaid_account, seed_plaid_item},
        transactions::{account, category, gid, part, transaction, updates},
    },
    transactions::{ImportRow, RecurringChargeDraft, Transaction, TransactionConnection, TransactionQuery},
};

const ORIGINAL_AT: &str = "2026-01-01T12:00:00Z";

struct World {
    pool: SqlitePool,
    account_id: i64,
    food: i64,
    coffee: i64,
    original: i64,
}

async fn world() -> Result<World> {
    let pool = crate::database::dbtest::open().await?;
    let account_id = account(&pool, "split-account").await?;
    let food = category(&pool, "Food", CategoryKind::Expense).await?.id;
    let coffee = category(&pool, "Coffee", CategoryKind::Expense).await?.id;
    let original = transaction(
        &pool,
        "old purchase",
        account_id,
        food,
        Cents(1000),
        ORIGINAL_AT.parse()?,
    )
    .await?;
    Ok(World {
        pool,
        account_id,
        food,
        coffee,
        original,
    })
}

impl World {
    async fn split(&self, parts: &[SplitPartInput]) -> Result<Vec<Transaction>> {
        split_transaction(&self.pool, self.original, parts).await?;
        self.parts().await
    }

    async fn parts(&self) -> Result<Vec<Transaction>> {
        Ok(split_parts_by_original_ids(&self.pool, &[self.original])
            .await?
            .remove(&self.original)
            .unwrap_or_default())
    }

    async fn listed_ids(&self) -> Result<Vec<i64>> {
        let mut ids = transactions(&self.pool, TransactionQuery::default())
            .await?
            .edges
            .into_iter()
            .map(|edge| edge.node.id)
            .collect::<Vec<_>>();
        ids.sort_unstable();
        Ok(ids)
    }

    async fn other(&self) -> Result<i64> {
        transaction(
            &self.pool,
            "new purchase",
            self.account_id,
            self.food,
            Cents(500),
            ORIGINAL_AT.parse()?,
        )
        .await
    }

    async fn follow_amount(&self, amount: i64) -> Result<()> {
        let mut connection = self.pool.acquire().await?;
        follow_original(
            &mut connection,
            OriginalUpdate {
                id: self.original,
                account_id: self.account_id,
                amount: Cents(amount),
                datetime: ORIGINAL_AT.parse::<chrono::DateTime<chrono::Utc>>()?.into(),
                posted_datetime: ORIGINAL_AT.parse::<chrono::DateTime<chrono::Utc>>()?.into(),
                original_name: None,
            },
        )
        .await
    }

    async fn stored(&self, id: i64) -> Result<Transaction> {
        Ok(transaction_by_id(&self.pool, id).await?.expect("stored transaction"))
    }

    async fn tag_count(&self, tag_id: i64) -> Result<i32> {
        Ok(tag_by_id(&self.pool, tag_id).await?.expect("tag").transaction_count)
    }
}

fn kept(id: i64, amount: i64, category_id: i64) -> SplitPartInput {
    SplitPartInput {
        id: Some(gid(GlobalIdType::Transaction, id)),
        ..part(amount, category_id)
    }
}

fn search(search: &str) -> TransactionsFilter {
    TransactionsFilter {
        datetime_range: None,
        category_ids: None,
        account_ids: None,
        owner_ids: None,
        is_reviewed: None,
        is_recurring: None,
        is_pending: None,
        is_hidden: None,
        merchant_prefix: None,
        original_prefix: None,
        exclude_transfers: None,
        exclude_income: None,
        amount_min: None,
        amount_max: None,
        exact_amount: None,
        tag_ids: None,
        untagged: None,
        search: Some(search.into()),
    }
}

fn global_ids(ids: &[i64]) -> Vec<GlobalId> {
    ids.iter()
        .map(|id| GlobalId::new(GlobalIdType::Transaction, *id))
        .collect()
}

fn ids(transactions: &[Transaction]) -> Vec<i64> {
    transactions.iter().map(|transaction| transaction.id).collect()
}
