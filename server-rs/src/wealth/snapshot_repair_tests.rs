use anyhow::Result;
use async_graphql::ID;
use sqlx::SqlitePool;

use super::{
    SnapshotDateRange, SnapshotDay, WealthService,
    snapshot_repair::{
        ACCOUNT_NOT_FOUND, ASSET_IDS_REQUIRED, ASSET_NOT_IN_SNAPSHOT, DUPLICATE_ASSET, HOLDINGS_REQUIRED,
        SAME_DAY_COPY, SNAPSHOT_NOT_FOUND,
    },
};
use crate::{
    database::dbtest,
    ids::{Date, GlobalId, GlobalIdType},
    money::Cents,
    schema::{AccountSnapshotsInput, SnapshotHoldingInput},
};

#[derive(Clone, Debug, PartialEq, sqlx::FromRow)]
pub(super) struct StoredLine {
    pub(super) asset_id: i64,
    pub(super) quantity: Option<f64>,
    pub(super) price: Option<f64>,
    pub(super) value_usd_cents: i64,
    pub(super) counts_toward_value: bool,
    pub(super) manual: bool,
}

pub(super) const STOCK: StoredLine = StoredLine {
    asset_id: 2,
    quantity: Some(1.0),
    price: Some(100.0),
    value_usd_cents: 10_000,
    counts_toward_value: true,
    manual: false,
};
pub(super) const FUND: StoredLine = StoredLine {
    asset_id: 3,
    quantity: None,
    price: None,
    value_usd_cents: 20_000,
    counts_toward_value: true,
    manual: false,
};
const TOKEN: StoredLine = StoredLine {
    asset_id: 4,
    quantity: Some(5.0),
    price: Some(10.0),
    value_usd_cents: 5_000,
    counts_toward_value: false,
    manual: false,
};

async fn service_in(timezone: &'static str) -> Result<(SqlitePool, WealthService)> {
    let pool = dbtest::open().await?;
    sqlx::query("INSERT INTO owners (id, name) VALUES (2, 'Owner')")
        .execute(&pool)
        .await?;
    sqlx::query("INSERT INTO accounts (id, external_id, owner_id, name, type) VALUES (2, 'account', 2, 'Account', 'DEPOSITORY'), (3, 'manual', 2, 'Manual', 'DEPOSITORY'), (4, 'cash', 2, 'Cash', 'DEPOSITORY'), (5, 'late', 2, 'Late', 'DEPOSITORY'), (6, 'value', 2, 'Value', 'DEPOSITORY')")
        .execute(&pool)
        .await?;
    sqlx::query("INSERT INTO assets (id, asset_type, identifier, classifier) VALUES (2, 'SECURITY', 'stock', 'PUBLIC'), (3, 'SECURITY', 'fund', 'PUBLIC'), (4, 'CRYPTO', 'token', 'CRYPTOCURRENCY'), (5, 'SECURITY', 'bond', 'PUBLIC')")
        .execute(&pool)
        .await?;
    sqlx::query("INSERT INTO account_balance_daily_snapshots (id, account_id, source, date, synced_at, balance_usd_cents) VALUES (20, 2, 'plaid', '2026-01-01', '2026-01-01T12:00:00Z', 30000), (21, 2, 'plaid', '2026-01-02', '2026-01-02T12:00:00Z', 15000), (22, 2, 'plaid', '2026-01-03', '2026-01-03T12:00:00Z', 7000), (30, 3, 'manual', '2026-01-01', '2026-01-01T12:00:00Z', 30000), (31, 3, 'manual', '2026-01-02', '2026-01-02T12:00:00Z', 10000), (32, 3, 'manual', '2026-01-03', '2026-01-03T12:00:00Z', 11000), (40, 4, 'manual', '2026-01-01', '2026-01-01T12:00:00Z', 5000), (41, 4, 'manual', '2026-01-02', '2026-01-02T12:00:00Z', 8000), (42, 4, 'manual', '2026-01-03', '2026-01-03T12:00:00Z', 8000), (50, 5, 'plaid', '2026-01-01', '2026-01-01T20:00:00Z', 100), (51, 5, 'plaid', '2026-01-02', '2026-01-02T20:00:00Z', 200), (52, 5, 'plaid', '2026-01-03', '2026-01-03T03:00:00Z', 300), (60, 6, 'manual', '2026-01-01', '2026-01-01T12:00:00Z', 20000), (61, 6, 'manual', '2026-01-02', '2026-01-02T12:00:00Z', 20000), (62, 6, 'manual', '2026-01-03', '2026-01-03T12:00:00Z', 35000)")
        .execute(&pool)
        .await?;
    sqlx::query("INSERT INTO asset_daily_holdings (snapshot_id, account_id, date, asset_id, quantity, price, value_usd_cents, counts_toward_value, manual) VALUES (20, 2, '2026-01-01', 2, 1, 100, 10000, 1, 0), (20, 2, '2026-01-01', 3, NULL, NULL, 20000, 1, 0), (20, 2, '2026-01-01', 4, 5, 10, 5000, 0, 0), (21, 2, '2026-01-02', 2, 1, 100, 10000, 1, 0), (21, 2, '2026-01-02', 5, 1, 50, 5000, 1, 0), (30, 3, '2026-01-01', 2, 3, 100, 30000, 1, 1), (31, 3, '2026-01-02', 2, 1, 100, 10000, 1, 1), (32, 3, '2026-01-03', 2, 1, 110, 11000, 1, 1), (60, 6, '2026-01-01', 2, 1, 100, 10000, 1, 1), (60, 6, '2026-01-01', 3, NULL, NULL, 10000, 1, 1), (61, 6, '2026-01-02', 2, 1, 100, 10000, 1, 1), (61, 6, '2026-01-02', 3, NULL, NULL, 10000, 1, 1), (62, 6, '2026-01-03', 2, 1, 100, 10000, 1, 1), (62, 6, '2026-01-03', 3, NULL, NULL, 25000, 1, 1)")
        .execute(&pool)
        .await?;
    Ok((
        pool.clone(),
        WealthService::new(pool, None, move || timezone.to_owned()),
    ))
}

pub(super) async fn service() -> Result<(SqlitePool, WealthService)> {
    service_in("UTC").await
}

fn account(id: i64) -> ID {
    GlobalId::new(GlobalIdType::Account, id).encoded_string().into()
}

pub(super) fn asset(id: i64) -> ID {
    GlobalId::new(GlobalIdType::Asset, id).encoded_string().into()
}

pub(super) fn day(day: u8) -> Date {
    Date::new(format!("2026-01-{day:02}")).unwrap()
}

pub(super) fn on(account_id: i64, date: u8) -> SnapshotDay {
    SnapshotDay {
        account_id: account(account_id),
        date: day(date),
    }
}

pub(super) fn line(asset_id: i64, quantity: Option<f64>, value_usd: i64) -> SnapshotHoldingInput {
    SnapshotHoldingInput {
        asset_id: asset(asset_id),
        quantity,
        value_usd: Cents(value_usd),
    }
}

pub(super) async fn stored_lines(pool: &SqlitePool, snapshot_id: i64) -> Result<Vec<StoredLine>> {
    Ok(sqlx::query_as("SELECT asset_id, quantity, price, value_usd_cents, counts_toward_value, manual FROM asset_daily_holdings WHERE snapshot_id = ? ORDER BY asset_id")
        .bind(snapshot_id)
        .fetch_all(pool)
        .await?)
}

pub(super) async fn stored_balance(pool: &SqlitePool, snapshot_id: i64) -> Result<i64> {
    Ok(
        sqlx::query_scalar("SELECT balance_usd_cents FROM account_balance_daily_snapshots WHERE id = ?")
            .bind(snapshot_id)
            .fetch_one(pool)
            .await?,
    )
}

#[tokio::test]
async fn upsert_edits_or_adds_listed_lines_and_keeps_the_rest_verbatim() -> Result<()> {
    let (pool, service) = service().await?;

    let changed = service
        .upsert_snapshot_holdings(&on(2, 1), vec![line(2, Some(2.0), 30_000), line(5, None, 4_000)])
        .await?;

    assert_eq!(changed.snapshot.balance_usd, Cents(54_000));
    assert_eq!(
        stored_lines(&pool, 20).await?,
        [
            StoredLine {
                quantity: Some(2.0),
                price: Some(150.0),
                value_usd_cents: 30_000,
                ..STOCK
            },
            FUND,
            TOKEN,
            StoredLine {
                asset_id: 5,
                value_usd_cents: 4_000,
                ..FUND
            },
        ]
    );
    assert_eq!(stored_balance(&pool, 21).await?, 15_000);
    Ok(())
}

#[tokio::test]
async fn upsert_on_a_balance_only_snapshot_sets_the_balance_to_the_holdings_sum() -> Result<()> {
    let (_, service) = service().await?;

    let changed = service
        .upsert_snapshot_holdings(&on(2, 3), vec![line(2, None, 100)])
        .await?;

    assert_eq!(changed.snapshot.balance_usd, Cents(100));
    Ok(())
}

#[tokio::test]
async fn remove_drops_only_the_listed_lines() -> Result<()> {
    let (pool, service) = service().await?;

    let changed = service.remove_snapshot_holdings(&on(2, 1), &[asset(3)]).await?;

    assert_eq!(changed.snapshot.balance_usd, Cents(10_000));
    assert_eq!(stored_lines(&pool, 20).await?, [STOCK, TOKEN]);
    assert_eq!(
        service
            .remove_snapshot_holdings(&on(2, 1), &[asset(2), asset(5)])
            .await
            .unwrap_err()
            .to_string(),
        ASSET_NOT_IN_SNAPSHOT
    );
    assert_eq!(
        service
            .remove_snapshot_holdings(&on(2, 1), &[])
            .await
            .unwrap_err()
            .to_string(),
        ASSET_IDS_REQUIRED
    );
    assert_eq!(stored_lines(&pool, 20).await?, [STOCK, TOKEN]);
    Ok(())
}

#[tokio::test]
async fn copy_replaces_the_target_with_the_source_line_for_line() -> Result<()> {
    let (pool, service) = service().await?;

    let copied = service.copy_account_snapshot(on(2, 1), day(2)).await?;

    assert_eq!(copied.snapshot.id, 21);
    assert_eq!(copied.snapshot.date, day(2));
    assert_eq!(copied.snapshot.balance_usd, Cents(30_000));
    assert_eq!(stored_lines(&pool, 21).await?, [STOCK, FUND, TOKEN]);
    assert_eq!(stored_lines(&pool, 20).await?, [STOCK, FUND, TOKEN]);
    assert_eq!(
        sqlx::query_as::<_, (String, String, String)>(
            "SELECT source, date, synced_at FROM account_balance_daily_snapshots WHERE id = 21"
        )
        .fetch_one(&pool)
        .await?,
        (
            "plaid".to_owned(),
            "2026-01-02".to_owned(),
            "2026-01-02T12:00:00Z".to_owned()
        )
    );

    let balance_only = service.copy_account_snapshot(on(2, 3), day(2)).await?;
    assert_eq!(balance_only.snapshot.balance_usd, Cents(7_000));
    assert!(stored_lines(&pool, 21).await?.is_empty());

    assert_eq!(
        service
            .copy_account_snapshot(on(2, 1), day(1))
            .await
            .unwrap_err()
            .to_string(),
        SAME_DAY_COPY
    );
    assert_eq!(
        service
            .copy_account_snapshot(on(2, 1), day(9))
            .await
            .unwrap_err()
            .to_string(),
        SNAPSHOT_NOT_FOUND
    );
    Ok(())
}

#[tokio::test]
async fn days_are_local_days_of_the_sync_time_and_resolve_to_the_newest_row() -> Result<()> {
    let (pool, service) = service_in("America/Los_Angeles").await?;
    let listed_ids = |start: u8, end: u8| {
        let service = &service;
        async move {
            let page = service
                .account_snapshots_in_range(
                    AccountSnapshotsInput {
                        account_id: account(5),
                        first: None,
                        after: None,
                    },
                    SnapshotDateRange {
                        start: Some(day(start)),
                        end: Some(day(end)),
                    },
                )
                .await?;
            anyhow::Ok(
                page.edges
                    .into_iter()
                    .map(|edge| (edge.node.id, edge.node.date))
                    .collect::<Vec<_>>(),
            )
        }
    };

    assert_eq!(listed_ids(2, 2).await?, [(52, day(2)), (51, day(2))]);
    assert_eq!(listed_ids(1, 1).await?, [(50, day(1))]);
    assert!(listed_ids(3, 3).await?.is_empty());

    let changed = service
        .upsert_snapshot_holdings(&on(5, 2), vec![line(2, None, 700)])
        .await?;
    assert_eq!(changed.snapshot.id, 52);
    assert_eq!(stored_balance(&pool, 51).await?, 200);
    assert_eq!(
        service
            .delete_account_snapshot(&on(5, 3))
            .await
            .unwrap_err()
            .to_string(),
        SNAPSHOT_NOT_FOUND
    );
    Ok(())
}

#[tokio::test]
async fn rejects_unknown_accounts_days_and_assets_without_writing() -> Result<()> {
    let (pool, service) = service().await?;
    let upsert = |day: SnapshotDay, holdings: Vec<SnapshotHoldingInput>| {
        let service = &service;
        async move {
            service
                .upsert_snapshot_holdings(&day, holdings)
                .await
                .unwrap_err()
                .to_string()
        }
    };

    assert_eq!(upsert(on(9, 1), vec![line(2, None, 100)]).await, ACCOUNT_NOT_FOUND);
    assert_eq!(upsert(on(2, 9), vec![line(2, None, 100)]).await, SNAPSHOT_NOT_FOUND);
    assert_eq!(upsert(on(2, 1), vec![line(99, None, 100)]).await, "asset 99 not found");
    assert_eq!(
        upsert(on(2, 1), vec![line(2, None, 100), line(2, None, 200)]).await,
        DUPLICATE_ASSET
    );
    assert_eq!(upsert(on(2, 1), Vec::new()).await, HOLDINGS_REQUIRED);
    assert_eq!(
        service
            .delete_account_snapshot(&on(9, 1))
            .await
            .unwrap_err()
            .to_string(),
        ACCOUNT_NOT_FOUND
    );
    assert_eq!(stored_lines(&pool, 20).await?, [STOCK, FUND, TOKEN]);
    Ok(())
}
