use anyhow::Result;
use chrono::{DateTime, Utc};
use sqlx::SqlitePool;

use crate::{
    accounts::{AccountType, UpsertAccount, store},
    database::queries,
    ids::{GlobalId, GlobalIdType},
    money::Cents,
    schema::{CategoryKind, SplitPartInput, TransactionUpdates},
    transactions::{Category, SyncedTransaction, TransactionSource, store as transaction_store},
};

pub fn gid(typ: GlobalIdType, id: i64) -> async_graphql::ID {
    async_graphql::ID::from(GlobalId::new(typ, id).encoded_string())
}

pub fn updates() -> TransactionUpdates {
    TransactionUpdates {
        merchant_name: None,
        notes: None,
        is_recurring: None,
        is_hidden: None,
        category_id: None,
        tag_ids: None,
    }
}

pub fn part(amount: i64, category_id: i64) -> SplitPartInput {
    SplitPartInput {
        id: None,
        amount: Cents(amount),
        category_id: gid(GlobalIdType::Category, category_id),
        merchant_name: None,
        notes: None,
        tag_ids: None,
        is_hidden: None,
    }
}

/// A seeded category with a PFC2 mapping, and a Plaid category string that maps to it.
pub async fn seeded_pfc2(pool: &SqlitePool) -> Result<(i64, String)> {
    Ok(transaction_store::categories(pool)
        .await?
        .into_iter()
        .find_map(|category| {
            category
                .plaid_pfc2_codes
                .first()
                .map(|code| (category.id, format!("PRIMARY:{code}")))
        })
        .expect("seeded PFC2 category"))
}

pub fn synced(amount: i64) -> SyncedTransaction {
    SyncedTransaction {
        external_id: "transaction".to_owned(),
        account_id: "split-account".to_owned(),
        amount: Cents(amount),
        datetime: "2026-09-06T12:00:00Z".parse().expect("valid datetime"),
        posted_datetime: "2026-09-06T12:00:00Z".parse().expect("valid datetime"),
        merchant_name: Some("Grocery".to_owned()),
        original_name: Some("Grocery".to_owned()),
        logo_url: None,
        plaid_category: None,
        raw_provider_json: Some("{}".to_owned()),
        source: TransactionSource::Plaid,
        pending: false,
        hidden_by_account: false,
        stage_for_llm: true,
    }
}

pub async fn account(pool: &SqlitePool, external_id: &str) -> Result<i64> {
    let owner = store::create_owner(pool, "Test owner").await?;
    store::upsert_account(
        pool,
        &UpsertAccount {
            external_id: external_id.to_owned(),
            connection_id: None,
            owner_id: owner.id,
            name: "Test account".into(),
            account_type: AccountType::Depository,
            subtype: Some("checking".into()),
            mask: None,
            notes: None,
            closed: false,
            hidden: false,
            needs_review: false,
        },
    )
    .await
}

pub async fn category(pool: &SqlitePool, name: &str, kind: CategoryKind) -> Result<Category> {
    let group = transaction_store::create_category_group(pool, &format!("{name} group"), "*", kind).await?;
    transaction_store::create_category(pool, name, "*", group.id).await
}

pub async fn transaction(
    pool: &SqlitePool,
    external_id: &str,
    account_id: i64,
    category_id: i64,
    amount: Cents,
    datetime: DateTime<Utc>,
) -> Result<i64> {
    Ok(queries::insert_transaction(
        pool,
        queries::InsertTransactionParams {
            source: "manual",
            external_id,
            account_id,
            amount_cents: amount,
            datetime: datetime.into(),
            posted_datetime: datetime.into(),
            merchant_name: Some(external_id),
            original_name: None,
            category_id,
            is_reviewed: category_id != 0,
            is_recurring: false,
            is_hidden: false,
            notes: None,
        },
    )
    .await?
    .id)
}
