use anyhow::Result;

use super::{
    snapshot_repair_tests::{FUND, STOCK, StoredLine, asset, day, line, on, service, stored_balance, stored_lines},
    store::PENDING_REVIEW_MESSAGE,
};

#[tokio::test]
async fn concurrent_remove_and_upsert_both_land() -> Result<()> {
    let (pool, service) = service().await?;
    let (day, removed_ids) = (on(2, 1), [asset(4)]);

    let (removed, upserted) = tokio::join!(
        service.remove_snapshot_holdings(&day, &removed_ids),
        service.upsert_snapshot_holdings(&day, vec![line(5, None, 4_000)]),
    );

    removed?;
    upserted?;
    assert_eq!(
        stored_lines(&pool, 20)
            .await?
            .iter()
            .map(|line| line.asset_id)
            .collect::<Vec<_>>(),
        [2, 3, 5]
    );
    assert_eq!(stored_balance(&pool, 20).await?, 34_000);
    Ok(())
}

#[tokio::test]
async fn edits_on_a_manual_snapshot_propagate_to_carry_forward_days_at_stored_prices() -> Result<()> {
    let (pool, service) = service().await?;
    let manual_stock = |quantity: f64, price: f64| StoredLine {
        quantity: Some(quantity),
        price: Some(price),
        value_usd_cents: (quantity * price * 100.0) as i64,
        manual: true,
        ..STOCK
    };

    service
        .upsert_snapshot_holdings(&on(3, 2), vec![line(2, Some(2.0), 20_000)])
        .await?;
    assert_eq!(stored_lines(&pool, 31).await?, [manual_stock(2.0, 100.0)]);
    assert_eq!(stored_lines(&pool, 32).await?, [manual_stock(2.0, 110.0)]);

    service.copy_account_snapshot(on(3, 1), day(2)).await?;
    assert_eq!(stored_lines(&pool, 31).await?, [manual_stock(3.0, 100.0)]);
    assert_eq!(stored_lines(&pool, 32).await?, [manual_stock(3.0, 110.0)]);
    assert_eq!(stored_balance(&pool, 32).await?, 33_000);

    service.remove_snapshot_holdings(&on(3, 2), &[asset(2)]).await?;
    assert!(stored_lines(&pool, 32).await?.is_empty());
    assert_eq!(stored_balance(&pool, 32).await?, 0);
    Ok(())
}

#[tokio::test]
async fn edits_wait_for_a_pending_review_then_unflag_and_drop_provider_states() -> Result<()> {
    let (pool, service) = service().await?;
    sqlx::query("UPDATE account_balance_daily_snapshots SET flagged = 1 WHERE id = 21")
        .execute(&pool)
        .await?;
    sqlx::query("INSERT INTO account_balance_snapshot_provider_states (snapshot_id, provider_balance_usd_cents, provider_holdings_json) VALUES (21, 15000, '[]')")
        .execute(&pool)
        .await?;
    sqlx::query("INSERT INTO account_balance_snapshot_reviews (account_id, first_flagged_date, latest_flagged_date, provider_balance_usd_cents, carry_forward_balance_usd_cents) VALUES (2, '2026-01-02', '2026-01-02', 1, 1)")
        .execute(&pool)
        .await?;
    let day = on(2, 2);
    let upsert = || service.upsert_snapshot_holdings(&day, vec![line(5, Some(1.0), 6_000)]);

    assert_eq!(upsert().await.unwrap_err().to_string(), PENDING_REVIEW_MESSAGE);
    sqlx::query("DELETE FROM account_balance_snapshot_reviews")
        .execute(&pool)
        .await?;
    let changed = upsert().await?;

    assert!(!changed.snapshot.flagged);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM account_balance_snapshot_provider_states")
            .fetch_one(&pool)
            .await?,
        0
    );
    Ok(())
}

#[tokio::test]
async fn balance_only_copy_carries_its_balance_into_manual_carry_forward_days() -> Result<()> {
    let (pool, service) = service().await?;

    service.copy_account_snapshot(on(4, 1), day(2)).await?;

    assert_eq!(stored_balance(&pool, 41).await?, 5_000);
    assert_eq!(stored_balance(&pool, 42).await?, 5_000);
    Ok(())
}

#[tokio::test]
async fn a_revalued_value_only_line_ends_the_carry_forward_chain() -> Result<()> {
    let (pool, service) = service().await?;
    let manual = |line: StoredLine| StoredLine { manual: true, ..line };
    let fund = manual(StoredLine {
        value_usd_cents: 10_000,
        ..FUND
    });

    service
        .upsert_snapshot_holdings(&on(6, 1), vec![line(2, Some(2.0), 20_000)])
        .await?;

    let doubled_stock = manual(StoredLine {
        quantity: Some(2.0),
        value_usd_cents: 20_000,
        ..STOCK
    });
    assert_eq!(stored_lines(&pool, 61).await?, [doubled_stock, fund.clone()]);
    assert_eq!(stored_balance(&pool, 61).await?, 30_000);
    assert_eq!(
        stored_lines(&pool, 62).await?,
        [
            manual(STOCK),
            StoredLine {
                value_usd_cents: 25_000,
                ..fund
            }
        ]
    );
    assert_eq!(stored_balance(&pool, 62).await?, 35_000);
    Ok(())
}
