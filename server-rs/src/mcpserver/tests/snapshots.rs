use anyhow::Result;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use super::{Client, all_scopes, global_id, identity, is_error, server, text};
use crate::{
    auth::Scope,
    ids::GlobalIdType,
    mcpserver::tools::CONFIRM_REQUIRED,
    testutil::store::{create_owner, seed_plaid_account, seed_plaid_item},
    wealth::{ACCOUNT_NOT_FOUND, ASSET_NOT_IN_SNAPSHOT, SNAPSHOT_NOT_FOUND},
};

const STOCK: i64 = 2;
const FUND: i64 = 3;
const TOKEN: i64 = 4;
const BOND: i64 = 5;
const DAY_1: &str = "2026-06-01";
const DAY_2: &str = "2026-06-02";

struct Seeded {
    account_id: String,
    first_snapshot_id: i64,
}

async fn seed(pool: &SqlitePool) -> Result<Seeded> {
    let owner = create_owner(pool, "Alex").await?;
    let (_, connection) = seed_plaid_item(pool, &owner, "item").await?;
    let account_id = seed_plaid_account(pool, &owner, &connection, "acc").await?;
    sqlx::query("INSERT INTO assets (id, asset_type, identifier, classifier) VALUES (2, 'SECURITY', 'stock', 'PUBLIC'), (3, 'SECURITY', 'fund', 'PUBLIC'), (4, 'CRYPTO', 'token', 'CRYPTOCURRENCY'), (5, 'SECURITY', 'bond', 'PUBLIC')")
        .execute(pool)
        .await?;
    let snapshot_ids = sqlx::query_scalar::<_, i64>("INSERT INTO account_balance_daily_snapshots (account_id, source, date, synced_at, balance_usd_cents) VALUES (?1, 'plaid', '2026-06-01', '2026-06-01T12:00:00Z', 30000), (?1, 'plaid', '2026-06-02', '2026-06-02T12:00:00Z', 20000) RETURNING id")
        .bind(account_id)
        .fetch_all(pool)
        .await?;
    sqlx::query("INSERT INTO asset_daily_holdings (snapshot_id, account_id, date, asset_id, quantity, price, value_usd_cents) VALUES (?2, ?1, '2026-06-01', 2, 2, 50, 10000), (?2, ?1, '2026-06-01', 3, NULL, NULL, 20000), (?3, ?1, '2026-06-02', 2, 2, 50, 10000), (?3, ?1, '2026-06-02', 4, 1, 40, 4000), (?3, ?1, '2026-06-02', 5, 1, 60, 6000)")
        .bind(account_id)
        .bind(snapshot_ids[0])
        .bind(snapshot_ids[1])
        .execute(pool)
        .await?;
    Ok(Seeded {
        account_id: global_id(GlobalIdType::Account, account_id),
        first_snapshot_id: snapshot_ids[0],
    })
}

fn asset(id: i64) -> String {
    global_id(GlobalIdType::Asset, id)
}

fn repaired_holdings() -> Value {
    json!([
        {"assetId": asset(FUND), "identifier": "fund", "quantity": null, "valueUSD": 200, "manual": false},
        {"assetId": asset(STOCK), "identifier": "stock", "quantity": 2.0, "valueUSD": 100, "manual": false},
    ])
}

async fn assert_day_2_repaired(client: &Client, account_id: &str) -> Result<()> {
    let listed = client
        .call("list_snapshots", json!({"accountId": account_id, "startDate": DAY_2}))
        .await?;
    assert!(!is_error(&listed), "{listed}");
    assert_eq!(text(&listed).lines().next(), Some("Fetched 1 snapshots (1 total)."));
    assert_eq!(
        listed["structuredContent"]["items"],
        json!([{"date": DAY_2, "balanceUSD": 300, "flagged": false, "holdings": repaired_holdings()}])
    );
    let net_worth = client.call("net_worth", json!({"asOfDate": DAY_2})).await?;
    assert!(!is_error(&net_worth), "{net_worth}");
    assert_eq!(net_worth["structuredContent"]["currentNetWorthUSD"], json!(300));
    Ok(())
}

#[tokio::test]
async fn copy_snapshot_restores_a_bad_day_from_the_previous_one() -> Result<()> {
    let (pool, server) = server().await?;
    let seeded = seed(&pool).await?;
    let client = Client::connect(server, Some(all_scopes())).await?;

    let copied = client
        .call(
            "copy_snapshot",
            json!({"accountId": seeded.account_id, "fromDate": DAY_1, "toDate": DAY_2, "confirm": true}),
        )
        .await?;

    assert!(!is_error(&copied), "{copied}");
    assert_eq!(
        text(&copied).lines().next(),
        Some("Copied 2026-06-01 onto snapshot for 2026-06-02; balance is now $300.00.")
    );
    assert_eq!(
        copied["structuredContent"]["snapshot"],
        json!({"date": DAY_2, "balanceUSD": 300, "flagged": false, "holdings": repaired_holdings()})
    );
    assert_day_2_repaired(&client, &seeded.account_id).await
}

#[tokio::test]
async fn holding_edits_restore_a_bad_day_line_by_line() -> Result<()> {
    let (pool, server) = server().await?;
    let seeded = seed(&pool).await?;
    let client = Client::connect(server, Some(all_scopes())).await?;

    let removed = client
        .call(
            "delete_snapshot_holdings",
            json!({"accountId": seeded.account_id, "date": DAY_2, "assetIds": [asset(TOKEN), asset(BOND)], "confirm": true}),
        )
        .await?;
    assert!(!is_error(&removed), "{removed}");
    assert_eq!(
        text(&removed).lines().next(),
        Some("Removed holdings from snapshot for 2026-06-02; balance is now $100.00.")
    );
    let updated = client
        .call(
            "update_snapshot_holdings",
            json!({"accountId": seeded.account_id, "date": DAY_2, "holdings": [{"assetId": asset(FUND), "quantity": null, "valueUSD": 200}]}),
        )
        .await?;

    assert!(!is_error(&updated), "{updated}");
    assert_eq!(
        text(&updated).lines().next(),
        Some("Updated snapshot for 2026-06-02; balance is now $300.00.")
    );
    assert_eq!(
        sqlx::query_as::<_, (Option<f64>, Option<f64>, i64)>(
            "SELECT quantity, price, value_usd_cents FROM asset_daily_holdings WHERE date = '2026-06-02' AND asset_id = 3"
        )
        .fetch_one(&pool)
        .await?,
        (None, None, 20_000)
    );
    assert_day_2_repaired(&client, &seeded.account_id).await
}

#[tokio::test]
async fn delete_snapshot_lets_the_previous_day_carry_forward() -> Result<()> {
    let (pool, server) = server().await?;
    let seeded = seed(&pool).await?;
    let client = Client::connect(server, Some(all_scopes())).await?;

    let deleted = client
        .call(
            "delete_snapshot",
            json!({"accountId": seeded.account_id, "date": DAY_2, "confirm": true}),
        )
        .await?;

    assert!(!is_error(&deleted), "{deleted}");
    assert_eq!(deleted["structuredContent"], json!({"success": true}));
    assert_eq!(text(&deleted).lines().next(), Some("Deleted snapshot for 2026-06-02."));
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT id FROM account_balance_daily_snapshots")
            .fetch_all(&pool)
            .await?,
        [seeded.first_snapshot_id]
    );
    let net_worth = client.call("net_worth", json!({"asOfDate": DAY_2})).await?;
    assert_eq!(net_worth["structuredContent"]["currentNetWorthUSD"], json!(300));
    Ok(())
}

#[tokio::test]
async fn list_snapshots_pages_within_a_date_range() -> Result<()> {
    let (pool, server) = server().await?;
    let seeded = seed(&pool).await?;
    let client = Client::connect(server, Some(all_scopes())).await?;

    let first = client
        .call(
            "list_snapshots",
            json!({"accountId": seeded.account_id, "endDate": DAY_2, "first": 1}),
        )
        .await?;
    let first = &first["structuredContent"];
    assert_eq!(first["items"][0]["date"], DAY_2);
    assert_eq!(first["totalCount"], 2);
    assert_eq!(first["pageInfo"]["hasNextPage"], true);
    let second = client
        .call(
            "list_snapshots",
            json!({"accountId": seeded.account_id, "endDate": DAY_2, "first": 1, "after": first["pageInfo"]["endCursor"]}),
        )
        .await?;
    assert_eq!(second["structuredContent"]["items"][0]["date"], DAY_1);
    assert_eq!(second["structuredContent"]["pageInfo"]["hasNextPage"], false);
    let first_day = client
        .call(
            "list_snapshots",
            json!({"accountId": seeded.account_id, "endDate": DAY_1}),
        )
        .await?;
    assert_eq!(first_day["structuredContent"]["totalCount"], 1);
    Ok(())
}

#[tokio::test]
async fn snapshot_tools_validate_input_and_scopes() -> Result<()> {
    let (pool, server) = server().await?;
    let seeded = seed(&pool).await?;
    let account_id = seeded.account_id.as_str();
    let unknown_account = global_id(GlobalIdType::Account, 999);
    let client = Client::connect(server.clone(), Some(all_scopes())).await?;
    let fund_line = json!([{"assetId": asset(FUND), "valueUSD": 200}]);

    for (tool, arguments, message) in [
        (
            "list_snapshots",
            json!({"accountId": unknown_account}),
            ACCOUNT_NOT_FOUND,
        ),
        (
            "update_snapshot_holdings",
            json!({"accountId": unknown_account, "date": DAY_2, "holdings": fund_line}),
            ACCOUNT_NOT_FOUND,
        ),
        (
            "update_snapshot_holdings",
            json!({"accountId": account_id, "date": "2026-07-01", "holdings": fund_line}),
            SNAPSHOT_NOT_FOUND,
        ),
        (
            "update_snapshot_holdings",
            json!({"accountId": account_id, "date": DAY_2, "holdings": [{"assetId": asset(999), "valueUSD": 200}]}),
            "asset 999 not found",
        ),
        (
            "delete_snapshot_holdings",
            json!({"accountId": account_id, "date": DAY_2, "assetIds": [asset(FUND)], "confirm": true}),
            ASSET_NOT_IN_SNAPSHOT,
        ),
        (
            "copy_snapshot",
            json!({"accountId": account_id, "fromDate": "2026-07-01", "toDate": DAY_2, "confirm": true}),
            SNAPSHOT_NOT_FOUND,
        ),
        (
            "delete_snapshot",
            json!({"accountId": account_id, "date": "2026-07-01", "confirm": true}),
            SNAPSHOT_NOT_FOUND,
        ),
    ] {
        let rejected = client.call(tool, arguments).await?;
        assert!(is_error(&rejected), "{tool}: {rejected}");
        assert_eq!(text(&rejected), message, "{tool}");
    }

    for (tool, arguments) in [
        (
            "delete_snapshot_holdings",
            json!({"accountId": account_id, "date": DAY_2, "assetIds": [asset(TOKEN)]}),
        ),
        (
            "copy_snapshot",
            json!({"accountId": account_id, "fromDate": DAY_1, "toDate": DAY_2}),
        ),
        ("delete_snapshot", json!({"accountId": account_id, "date": DAY_2})),
    ] {
        let unbound = client.call(tool, arguments.clone()).await?;
        assert!(is_error(&unbound), "{tool}: {unbound}");
        assert!(text(&unbound).contains("missing field `confirm`"), "{tool}: {unbound}");
        let mut unconfirmed = arguments;
        unconfirmed["confirm"] = json!(false);
        let unconfirmed = client.call(tool, unconfirmed).await?;
        assert!(is_error(&unconfirmed), "{tool}: {unconfirmed}");
        assert_eq!(text(&unconfirmed), CONFIRM_REQUIRED, "{tool}");
    }

    let reader = Client::connect(server.clone(), Some(identity(&[Scope::ReadWealth]))).await?;
    let listed = reader.call("list_snapshots", json!({"accountId": account_id})).await?;
    assert!(!is_error(&listed), "{listed}");
    assert_eq!(text(&listed).lines().next(), Some("Fetched 2 snapshots (2 total)."));
    assert_eq!(
        listed["structuredContent"]["items"],
        json!([
            {"date": DAY_2, "balanceUSD": 200, "flagged": false},
            {"date": DAY_1, "balanceUSD": 300, "flagged": false},
        ])
    );
    let denied = reader
        .call(
            "update_snapshot_holdings",
            json!({"accountId": account_id, "date": DAY_2, "holdings": fund_line}),
        )
        .await?;
    assert!(is_error(&denied));
    assert_eq!(text(&denied), "forbidden: write:wealth access required");
    let writer = Client::connect(server.clone(), Some(identity(&[Scope::WriteWealth]))).await?;
    let updated = writer
        .call(
            "update_snapshot_holdings",
            json!({"accountId": account_id, "date": DAY_2, "holdings": fund_line}),
        )
        .await?;
    assert!(!is_error(&updated), "{updated}");
    assert_eq!(
        updated["structuredContent"]["snapshot"],
        json!({"date": DAY_2, "balanceUSD": 400, "flagged": false})
    );
    let unprivileged = Client::connect(server, Some(identity(&[Scope::ReadAccounts]))).await?;
    let denied = unprivileged
        .call("list_snapshots", json!({"accountId": account_id}))
        .await?;
    assert!(is_error(&denied));
    assert_eq!(text(&denied), "forbidden: read:wealth access required");
    Ok(())
}
