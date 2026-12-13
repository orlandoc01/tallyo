use anyhow::Result;
use serde_json::json;

use super::coinbase_test_world::{PLAIN, SeedAsset, World, held};
use crate::testutil::coinbase_mock::account;

fn wallets(codes: &[&str]) -> serde_json::Value {
    codes.iter().map(|code| account("wallet", code, "1")).collect()
}

#[tokio::test]
async fn match_1_prefers_the_asset_already_carrying_the_coinbase_source() -> Result<()> {
    let world = World::new().await?;
    let merged = world
        .asset(SeedAsset {
            asset_type: "SECURITY",
            identifier: "IBIT",
            ..PLAIN
        })
        .await?;
    world.adapter_source(merged, "coinbase", "BTC").await?;
    world.crypto("btc").await?;

    assert_eq!(
        world.sync(wallets(&["BTC"]), json!({"BTC": "0.5"})).await?,
        [held("BTC", "SECURITY", "IBIT", "PUBLIC", 1.0, 200)]
    );
    Ok(())
}

#[tokio::test]
async fn match_2_puts_fiat_on_currency_assets() -> Result<()> {
    let world = World::new().await?;
    world.crypto("EUR").await?;

    assert_eq!(
        world
            .sync(
                json!([account("fiat", "USD", "10"), account("fiat", "EUR", "10")]),
                json!({"EUR": "0.8"}),
            )
            .await?,
        [
            held("EUR", "CURRENCY", "EUR", "CASH", 10.0, 1_250),
            held("USD", "CURRENCY", "USD", "CASH", 10.0, 1_000),
        ]
    );
    let usd_asset_id =
        sqlx::query_scalar::<_, i64>("SELECT asset_id FROM asset_adapter_sources WHERE source_id = 'USD'")
            .fetch_one(&world.pool)
            .await?;
    assert_eq!(usd_asset_id, 1);
    Ok(())
}

#[tokio::test]
async fn match_3_reuses_a_curated_debank_native_before_any_ticker_match() -> Result<()> {
    let world = World::new().await?;
    let native = world.crypto("eth:eth").await?;
    world.adapter_source(native, "debank", "eth:eth").await?;
    world.crypto("eth").await?;
    world.crypto("matic:matic").await?;
    let spoof = world.crypto("base:0xspoof").await?;
    world.adapter_source(spoof, "debank", "base:0xspoof").await?;
    sqlx::query("UPDATE assets SET name = 'LINK', additional = '{\"token_symbol\":\"LINK\"}' WHERE id = ?")
        .bind(spoof)
        .execute(&world.pool)
        .await?;

    assert_eq!(
        world
            .sync(
                wallets(&["ETH", "POL", "LINK"]),
                json!({"ETH": "0.5", "POL": "0.5", "LINK": "0.5"})
            )
            .await?,
        [
            held("ETH", "CRYPTO", "eth:eth", "PUBLIC", 1.0, 200),
            held("LINK", "CRYPTO", "LINK", "CRYPTOCURRENCY", 1.0, 200),
            held("POL", "CRYPTO", "POL", "CRYPTOCURRENCY", 1.0, 200),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn match_4_unifies_only_with_one_unambiguous_crypto_asset() -> Result<()> {
    let world = World::new().await?;
    world.crypto("sol").await?;
    world
        .asset(SeedAsset {
            identifier: "ada",
            classifier: "CRYPTOCURRENCY",
            ..PLAIN
        })
        .await?;
    let plaid_crypto = world
        .asset(SeedAsset {
            asset_type: "SECURITY",
            identifier: "doge",
            ..PLAIN
        })
        .await?;
    sqlx::query("UPDATE assets SET additional = '{\"plaid_security_type\":\"cryptocurrency\"}' WHERE id = ?")
        .bind(plaid_crypto)
        .execute(&world.pool)
        .await?;
    world.tracked("Ripple note", "xrp-usd", 1.0).await?;

    world
        .asset(SeedAsset {
            asset_type: "SECURITY",
            identifier: "btc",
            ..PLAIN
        })
        .await?;
    world.tracked("Litecoin note", "LTC", 1.0).await?;
    world.tracked("Tenth of a dot", "DOT-USD", 0.1).await?;
    world.tracked("Uniswap note", "UNI-USD", 1.0).await?;
    world.tracked("Other Uniswap note", "uni-usd", 1.0).await?;
    let wrapped = world.crypto("ATOM").await?;
    world.adapter_source(wrapped, "coinbase", "STATOM").await?;

    let codes = ["SOL", "ADA", "DOGE", "XRP", "BTC", "LTC", "DOT", "UNI", "ATOM"];
    let rates = codes.iter().map(|code| ((*code).to_owned(), json!("0.5"))).collect();
    assert_eq!(
        world.sync(wallets(&codes), serde_json::Value::Object(rates)).await?,
        [
            held("ADA", "OTHER", "ada", "CRYPTOCURRENCY", 1.0, 200),
            held("ATOM", "CRYPTO", "coinbase:ATOM", "CRYPTOCURRENCY", 1.0, 200),
            held("BTC", "CRYPTO", "BTC", "CRYPTOCURRENCY", 1.0, 200),
            held("DOGE", "SECURITY", "doge", "PUBLIC", 1.0, 200),
            held("DOT", "CRYPTO", "DOT", "CRYPTOCURRENCY", 1.0, 200),
            held("LTC", "CRYPTO", "LTC", "CRYPTOCURRENCY", 1.0, 200),
            held("SOL", "CRYPTO", "sol", "PUBLIC", 1.0, 200),
            held("UNI", "CRYPTO", "UNI", "CRYPTOCURRENCY", 1.0, 200),
            held("XRP", "OTHER", "Ripple note", "PUBLIC", 1.0, 200),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn the_exact_crypto_asset_wins_over_other_candidates_and_keeps_its_own_price() -> Result<()> {
    let world = World::new().await?;
    let manual = world.crypto("BTC").await?;
    let plaid_crypto = world
        .asset(SeedAsset {
            asset_type: "SECURITY",
            identifier: "BTC",
            ..PLAIN
        })
        .await?;
    sqlx::query("UPDATE assets SET additional = '{\"plaid_security_type\":\"cryptocurrency\"}' WHERE id = ?")
        .bind(plaid_crypto)
        .execute(&world.pool)
        .await?;
    sqlx::query("UPDATE assets SET last_price = 9, user_edited = 1 WHERE id = ?")
        .bind(manual)
        .execute(&world.pool)
        .await?;

    assert_eq!(
        world.sync(wallets(&["BTC"]), json!({"BTC": "0.5"})).await?,
        [held("BTC", "CRYPTO", "BTC", "PUBLIC", 1.0, 200)]
    );
    assert_eq!(world.name_and_price(manual).await?, ("Seeded".to_owned(), Some(9.0)));
    Ok(())
}

#[tokio::test]
async fn a_code_whose_crypto_asset_stands_for_another_code_gets_an_asset_of_its_own() -> Result<()> {
    let world = World::new().await?;
    let wrapped = world
        .asset(SeedAsset {
            asset_type: "CRYPTO",
            identifier: "WBTC",
            tracking: Some(("BTC-USD", 1.0)),
            ..PLAIN
        })
        .await?;
    world.adapter_source(wrapped, "coinbase", "BTC").await?;

    assert_eq!(
        world
            .sync(wallets(&["BTC", "WBTC"]), json!({"BTC": "0.5", "WBTC": "0.25"}))
            .await?,
        [
            held("BTC", "CRYPTO", "WBTC", "PUBLIC", 1.0, 200),
            held("WBTC", "CRYPTO", "coinbase:WBTC", "CRYPTOCURRENCY", 1.0, 400),
        ]
    );
    let symbol = sqlx::query_scalar::<_, String>(
        "SELECT json_extract(additional, '$.token_symbol') FROM assets WHERE identifier = 'coinbase:WBTC'",
    )
    .fetch_one(&world.pool)
    .await?;
    assert_eq!(symbol, "WBTC");
    Ok(())
}

#[tokio::test]
async fn a_matched_asset_keeps_its_name_and_any_price_it_owns() -> Result<()> {
    let world = World::new().await?;
    let untracked = world.crypto("sol").await?;
    let user_edited = world.crypto("ada").await?;
    let forced = world.crypto("doge").await?;
    let tracked = world.tracked("Ripple note", "XRP-USD", 1.0).await?;
    sqlx::query("UPDATE assets SET last_price = 9")
        .execute(&world.pool)
        .await?;
    sqlx::query("UPDATE assets SET user_edited = 1 WHERE id = ?")
        .bind(user_edited)
        .execute(&world.pool)
        .await?;
    sqlx::query("UPDATE assets SET forced_usd_price = 7 WHERE id = ?")
        .bind(forced)
        .execute(&world.pool)
        .await?;

    let held_values = world
        .sync(
            wallets(&["SOL", "ADA", "DOGE", "XRP"]),
            json!({"SOL": "0.5", "ADA": "0.5", "XRP": "0.5"}),
        )
        .await?
        .into_iter()
        .map(|held| held.value_usd_cents)
        .collect::<Vec<_>>();

    // Coinbase's rate values every holding it has one for; DOGE has none and falls back to its forced price.
    assert_eq!(held_values, [200, 700, 200, 200]);
    // Only the plain matched asset takes Coinbase's price as its own, as an asset Coinbase created would.
    assert_eq!(world.name_and_price(untracked).await?, ("Seeded".to_owned(), Some(2.0)));
    for kept in [user_edited, forced, tracked] {
        assert_eq!(world.name_and_price(kept).await?, ("Seeded".to_owned(), Some(9.0)));
    }

    sqlx::query("UPDATE assets SET forced_usd_price = NULL WHERE id = ?")
        .bind(forced)
        .execute(&world.pool)
        .await?;
    let by_last_price = world.sync(wallets(&["DOGE"]), json!({"USD": "1"})).await?;
    assert_eq!(by_last_price, [held("DOGE", "CRYPTO", "doge", "PUBLIC", 1.0, 900)]);
    Ok(())
}

#[tokio::test]
async fn match_5_creates_crypto_assets_and_drops_unknown_dust() -> Result<()> {
    let world = World::new().await?;
    let known_dust = world.crypto("pepe").await?;
    let rates = json!({"USDC": "1", "XRP": "2", "SHIB": "100", "PEPE": "100"});

    assert_eq!(
        world
            .sync(
                json!([
                    account("wallet", "USDC", "5"),
                    account("wallet", "XRP", "0.1"),
                    account("wallet", "SHIB", "4.9"),
                    account("wallet", "PEPE", "1"),
                ]),
                rates,
            )
            .await?,
        [
            held("PEPE", "CRYPTO", "pepe", "PUBLIC", 1.0, 1),
            held("USDC", "CRYPTO", "USDC", "STABLECOIN", 5.0, 500),
            held("XRP", "CRYPTO", "XRP", "CRYPTOCURRENCY", 0.1, 5),
        ]
    );
    let pepe_source =
        sqlx::query_scalar::<_, i64>("SELECT asset_id FROM asset_adapter_sources WHERE source_id = 'PEPE'")
            .fetch_one(&world.pool)
            .await?;
    assert_eq!(pepe_source, known_dust);
    let (symbol, name) = sqlx::query_as::<_, (String, String)>(
        "SELECT json_extract(additional, '$.token_symbol'), name FROM assets WHERE identifier = 'XRP'",
    )
    .fetch_one(&world.pool)
    .await?;
    assert_eq!((symbol.as_str(), name.as_str()), ("XRP", "XRP Coin"));
    Ok(())
}

#[tokio::test]
async fn codes_a_user_merged_into_one_asset_fold_into_one_holding() -> Result<()> {
    let world = World::new().await?;
    let merged = world.crypto("Bitcoin").await?;
    world.adapter_source(merged, "coinbase", "BTC").await?;
    world.adapter_source(merged, "coinbase", "WBTC").await?;

    world
        .sync(wallets(&["BTC", "WBTC"]), json!({"BTC": "0.5", "WBTC": "0.25"}))
        .await?;

    let holdings = sqlx::query_as::<_, (i64, f64, i64)>(
        "SELECT h.asset_id, h.quantity, h.value_usd_cents FROM asset_daily_holdings h",
    )
    .fetch_all(&world.pool)
    .await?;
    assert_eq!(holdings, [(merged, 2.0, 600)]);
    let balance = sqlx::query_scalar::<_, i64>("SELECT balance_usd_cents FROM account_balance_daily_snapshots")
        .fetch_one(&world.pool)
        .await?;
    assert_eq!(balance, 600);
    Ok(())
}
