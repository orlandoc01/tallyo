use anyhow::Result;
use chrono::{Days, Utc};
use sqlx::SqlitePool;

use super::credit_card_stats;
use crate::{
    accounts::{
        AccountType, Connection, Owner,
        store::{create_connection, create_manual_account, update_account, upsert_account, upsert_plaid_item},
    },
    database::{dbtest, queries},
    ids::Date,
    money::Cents,
    testutil::store::{
        account_update, card_details, create_owner, linked_account, manual_card, seed_plaid_item, set_card,
    },
};

async fn linked_card(pool: &SqlitePool, owner: &Owner, connection_id: i64, external_id: &str) -> Result<i64> {
    let mut account = linked_account(owner, connection_id, external_id);
    account.account_type = AccountType::Credit;
    upsert_account(pool, &account).await
}

async fn second_connection_named_institution(pool: &SqlitePool, owner: &Owner, item_id: i64) -> Result<Connection> {
    let credential_id: i64 = sqlx::query_scalar("SELECT credential_id FROM plaid_items WHERE id = ?")
        .bind(item_id)
        .fetch_one(pool)
        .await?;
    let second_item = upsert_plaid_item(
        pool,
        queries::UpsertPlaidItemParams {
            external_id: "item-2",
            credential_id,
            access_token: "token",
            institution_id: Some("ins"),
            logo_url: None,
            next_sync_at: None,
            next_recurring_sync_at: None,
            next_balance_sync_at: None,
            plaid_investments_enabled: false,
            plaid_liabilities_enabled: false,
        },
    )
    .await?;
    Ok(create_connection(pool, second_item, Some("Institution"), owner.id)
        .await?
        .connection)
}

fn today_plus(days: u64) -> Date {
    Date::from(Utc::now().date_naive() + Days::new(days))
}

#[tokio::test]
async fn credit_card_stats_count_open_cards_per_owner_and_institution() -> Result<()> {
    let pool = dbtest::open().await?;
    let alex = create_owner(&pool, "alex").await?;
    let (item_id, first) = seed_plaid_item(&pool, &alex, "item-1").await?;
    let second = second_connection_named_institution(&pool, &alex, item_id).await?;
    let soon = linked_card(&pool, &alex, first.id, "soon").await?;
    set_card(&pool, soon, card_details(Some(1_000_000), Some(today_plus(10)))).await?;
    let later = linked_card(&pool, &alex, second.id, "later").await?;
    set_card(&pool, later, card_details(Some(500_000), Some(today_plus(90)))).await?;
    let closed = linked_card(&pool, &alex, second.id, "closed").await?;
    let mut update = account_update(None, None);
    update.closed = Some(true);
    update.credit_card = Some(card_details(Some(9_900_000), Some(today_plus(1))));
    update_account(&pool, closed, update).await?;
    let manual = create_manual_account(&pool, manual_card(&alex, "Store card", Some(card_details(None, None)))).await?;
    let bare = create_manual_account(&pool, manual_card(&alex, "Bare card", None)).await?;
    let sam = create_owner(&pool, "sam").await?;
    create_manual_account(
        &pool,
        manual_card(&sam, "Sam card", Some(card_details(Some(100), None))),
    )
    .await?;
    let edge = create_manual_account(
        &pool,
        manual_card(&sam, "Edge", Some(card_details(None, Some(today_plus(60))))),
    )
    .await?;
    create_manual_account(
        &pool,
        manual_card(&sam, "Beyond", Some(card_details(None, Some(today_plus(61))))),
    )
    .await?;

    let stats = credit_card_stats(&pool, None).await?;
    assert_eq!(stats.len(), 2);
    let alex_stats = &stats[0];
    assert_eq!(alex_stats.owner, alex);
    assert_eq!(alex_stats.open_cards, 4);
    assert_eq!(
        alex_stats
            .per_institution
            .iter()
            .map(|count| (count.institution_name.as_deref(), count.count))
            .collect::<Vec<_>>(),
        [(Some("Institution"), 2), (None, 2)]
    );
    assert_eq!(alex_stats.total_credit_limit, Cents(1_500_000));
    assert_eq!(
        alex_stats
            .upcoming_annual_fees
            .iter()
            .map(|account| account.id)
            .collect::<Vec<_>>(),
        [soon]
    );
    assert!(
        [manual.id, bare.id]
            .iter()
            .all(|id| alex_stats.upcoming_annual_fees.iter().all(|a| a.id != *id))
    );
    assert_eq!(stats[1].owner, sam);
    assert_eq!(stats[1].total_credit_limit, Cents(100));
    assert_eq!(
        stats[1]
            .upcoming_annual_fees
            .iter()
            .map(|account| account.id)
            .collect::<Vec<_>>(),
        [edge.id]
    );

    let filtered = credit_card_stats(&pool, Some(&[sam.id])).await?;
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].owner, sam);
    Ok(())
}
