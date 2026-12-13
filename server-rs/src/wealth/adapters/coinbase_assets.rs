use std::collections::BTreeMap;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use sqlx::SqlitePool;

use crate::{
    clients::coinbase::{Account, CurrencyKind},
    schema::{AssetClassifier, AssetType},
    wealth::{AdapterSource, AssetDailyHolding, AssetRecord, AssetUpsert, SyncerId, store},
};

use super::debank::stable_symbol;

const HELD_ACCOUNT_TYPES: [&str; 3] = ["wallet", "vault", "fiat"];
const FIAT_ACCOUNT_TYPE: &str = "fiat";

// Coinbase currency code to the DeBank identifier of the same chain-native coin.
const DEBANK_NATIVES: [(&str, &str); 4] = [
    ("ETH", "eth:eth"),
    ("POL", "matic:matic"),
    ("BNB", "bsc:bsc"),
    ("AVAX", "avax:avax"),
];

#[derive(Clone, Debug, PartialEq)]
pub(super) struct CurrencyBalance {
    pub(super) code: String,
    pub(super) name: Option<String>,
    pub(super) kind: CurrencyKind,
    pub(super) quantity: f64,
}

pub(super) fn currency_balances(accounts: &[Account]) -> Result<Vec<CurrencyBalance>> {
    accounts
        .iter()
        .filter(|account| is_held(account))
        .try_fold(BTreeMap::<String, CurrencyBalance>::new(), |mut balances, account| {
            let code = account.currency.code.trim().to_ascii_uppercase();
            anyhow::ensure!(!code.is_empty(), "coinbase account {} has no currency code", account.id);
            let quantity = decimal_amount(&account.balance.amount)
                .with_context(|| format!("parse coinbase balance for account {}", account.id))?;
            balances
                .entry(code.clone())
                .or_insert_with(|| CurrencyBalance {
                    code,
                    name: account
                        .currency
                        .name
                        .as_deref()
                        .map(str::trim)
                        .filter(|name| !name.is_empty())
                        .map(str::to_owned),
                    kind: currency_kind(account),
                    quantity: 0.0,
                })
                .quantity += quantity;
            Ok(balances)
        })
        .map(|balances| {
            balances
                .into_values()
                .filter(|balance| balance.quantity != 0.0)
                .collect()
        })
}

fn is_held(account: &Account) -> bool {
    let held = HELD_ACCOUNT_TYPES.contains(&account.kind.as_str());
    if !held && decimal_amount(&account.balance.amount).map_or(true, |quantity| quantity != 0.0) {
        tracing::warn!(
            account_type = account.kind,
            code = account.currency.code,
            "coinbase: balance in an unsupported account type is not counted"
        );
    }
    held
}

fn currency_kind(account: &Account) -> CurrencyKind {
    match account.currency.kind {
        _ if account.kind == FIAT_ACCOUNT_TYPE => CurrencyKind::Fiat,
        CurrencyKind::Fiat => CurrencyKind::Fiat,
        CurrencyKind::Crypto | CurrencyKind::Other => CurrencyKind::Crypto,
    }
}

fn decimal_amount(value: &str) -> Result<f64> {
    let amount: f64 = value.trim().parse().context("parse decimal amount")?;
    anyhow::ensure!(amount.is_finite(), "parse decimal amount: not a finite number");
    Ok(amount)
}

fn coinbase_source(code: &str) -> AdapterSource {
    AdapterSource {
        adapter: SyncerId::Coinbase,
        source_id: code.to_owned(),
    }
}

pub(super) enum AssetMatch {
    Existing(Box<AssetRecord>),
    New { identifier: String },
}

impl AssetMatch {
    pub(super) fn existing(&self) -> Option<&AssetRecord> {
        match self {
            Self::Existing(record) => Some(record),
            Self::New { .. } => None,
        }
    }
}

/// A match found any way other than its Coinbase source gets that source registered, so it sticks.
pub(super) async fn asset_match(pool: &SqlitePool, balance: &CurrencyBalance) -> Result<AssetMatch> {
    let source = coinbase_source(&balance.code);
    if let Some(record) = store::asset_record_by_adapter_source(pool, &source).await? {
        return Ok(AssetMatch::Existing(Box::new(record)));
    }
    let found = match balance.kind {
        CurrencyKind::Fiat => store::asset_by_key(pool, AssetType::Currency, &balance.code)
            .await?
            .map_or_else(
                || new_asset(&balance.code),
                |record| AssetMatch::Existing(Box::new(record)),
            ),
        CurrencyKind::Crypto | CurrencyKind::Other => crypto_match(pool, &balance.code).await?,
    };
    if let AssetMatch::Existing(record) = &found {
        store::register_asset_adapter_source(pool, record.asset.id, &source).await?;
    }
    Ok(found)
}

fn new_asset(identifier: &str) -> AssetMatch {
    AssetMatch::New {
        identifier: identifier.to_owned(),
    }
}

async fn crypto_match(pool: &SqlitePool, code: &str) -> Result<AssetMatch> {
    if let Some(native) = debank_native(pool, code).await? {
        return Ok(AssetMatch::Existing(Box::new(native)));
    }
    let maybe_exact = store::asset_by_key(pool, AssetType::Crypto, code).await?;
    let exact_stands_for_another_code = match &maybe_exact {
        Some(exact) => has_coinbase_source(pool, exact.asset.id).await?,
        None => false,
    };
    let maybe_record = match maybe_exact {
        Some(exact) if !exact_stands_for_another_code => Some(exact),
        _ => store::sole_crypto_asset_candidate(pool, code).await?,
    };
    Ok(match maybe_record {
        Some(record) => AssetMatch::Existing(Box::new(record)),
        // CRYPTO/<CODE> is taken by another Coinbase code, so the new asset needs an identifier of its own.
        None if exact_stands_for_another_code => new_asset(&format!("coinbase:{code}")),
        None => new_asset(code),
    })
}

async fn has_coinbase_source(pool: &SqlitePool, asset_id: i64) -> Result<bool> {
    Ok(store::asset_adapter_sources_by_asset_ids(pool, &[asset_id])
        .await?
        .into_values()
        .flatten()
        .any(|source| Some(source.source_adapter) == SyncerId::Coinbase.asset_source_adapter()))
}

async fn debank_native(pool: &SqlitePool, code: &str) -> Result<Option<AssetRecord>> {
    let Some((_, identifier)) = DEBANK_NATIVES.iter().find(|(native, _)| *native == code) else {
        return Ok(None);
    };
    store::asset_record_by_adapter_source(
        pool,
        &AdapterSource {
            adapter: SyncerId::Debank,
            source_id: (*identifier).to_owned(),
        },
    )
    .await
}

pub(super) fn holding(
    balance: CurrencyBalance,
    asset_match: &AssetMatch,
    maybe_coinbase_price: Option<f64>,
    now: DateTime<Utc>,
) -> AssetDailyHolding {
    let source = coinbase_source(&balance.code);
    let maybe_existing = asset_match.existing();
    let (asset_type, identifier, classifier) = match (asset_match, balance.kind) {
        (AssetMatch::Existing(record), _) => (
            record.asset.asset_type,
            record.asset.identifier.clone(),
            record.asset.classifier,
        ),
        (AssetMatch::New { identifier }, CurrencyKind::Fiat) => {
            (AssetType::Currency, identifier.clone(), AssetClassifier::Cash)
        }
        (AssetMatch::New { identifier }, _) if stable_symbol(Some(&balance.code)) => {
            (AssetType::Crypto, identifier.clone(), AssetClassifier::Stablecoin)
        }
        (AssetMatch::New { identifier }, _) => (AssetType::Crypto, identifier.clone(), AssetClassifier::Cryptocurrency),
    };
    let new_crypto = maybe_existing.is_none() && asset_type == AssetType::Crypto;
    // An asset the user edited, tracks by ticker or force-prices keeps its own price; Coinbase only values the holding.
    let last_price = maybe_coinbase_price.filter(|_| {
        maybe_existing.is_none_or(|record| {
            !record.user_edited && record.asset.tracking_ticker.is_none() && record.asset.forced_usd_price.is_none()
        })
    });
    let maybe_price = maybe_coinbase_price
        .or_else(|| maybe_existing.and_then(|record| record.asset.forced_usd_price.or(record.asset.current_price)));
    AssetDailyHolding {
        asset_id: 0,
        asset: Some(AssetUpsert {
            asset_type,
            identifier,
            name: balance.name.clone(),
            classifier,
            user_edited: false,
            user_created: false,
            forced_usd_price: None,
            tracking_ticker: None,
            tracking_multiplier: 1.0,
            last_price,
            last_price_at: last_price.map(|_| now),
            adapter_source: Some(source.clone()),
            plaid_security_type: None,
            cusip: None,
            isin: None,
            simple_fin_cost_basis: None,
            simple_fin_purchase_price: None,
            line_type: None,
            chain_id: None,
            token_id: None,
            token_symbol: new_crypto.then(|| balance.code.clone()),
            token_name: balance.name.clone().filter(|_| new_crypto),
            project_name: None,
            real_estate: None,
        }),
        adapter_source: Some(source),
        adapter_sources: Vec::new(),
        price_update: None,
        quantity: Some(balance.quantity),
        price: maybe_price,
        value_usd: maybe_price.map_or(0.0, |price| balance.quantity * price),
        counts_toward_value: true,
        manual: false,
        line_type: String::new(),
        chain_id: String::new(),
        project_name: None,
        token_id: String::new(),
        identifier: balance.code.clone(),
        token_symbol: Some(balance.code),
        token_name: balance.name,
        provider_price: maybe_coinbase_price,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{CurrencyBalance, currency_balances};
    use crate::{
        clients::coinbase::{Account, CurrencyKind},
        testutil::coinbase_mock::account,
    };

    #[test]
    fn sums_held_account_types_per_code_and_skips_zero_totals() {
        let accounts: Vec<Account> = serde_json::from_value(json!([
            account("wallet", "BTC", "0.25"),
            account("vault", " btc ", "0.5"),
            account("dex_wallet", "BTC", "4"),
            account("staking", "BTC", "unreadable"),
            account("wallet", "DOGE", "0.00000000"),
            account("wallet", "SOL", "3"),
            account("vault", "SOL", "-3"),
            account("fiat", "USD", "12.50"),
            {"id": "bare", "type": "wallet", "currency": {"code": "XRP", "name": " "}, "balance": {"amount": "2"}},
        ]))
        .unwrap();

        assert_eq!(
            currency_balances(&accounts).unwrap(),
            [
                CurrencyBalance {
                    code: "BTC".to_owned(),
                    name: Some("BTC Coin".to_owned()),
                    kind: CurrencyKind::Crypto,
                    quantity: 0.75,
                },
                CurrencyBalance {
                    code: "USD".to_owned(),
                    name: Some("USD Coin".to_owned()),
                    kind: CurrencyKind::Fiat,
                    quantity: 12.5,
                },
                CurrencyBalance {
                    code: "XRP".to_owned(),
                    name: None,
                    kind: CurrencyKind::Crypto,
                    quantity: 2.0,
                },
            ]
        );
    }

    #[test]
    fn rejects_held_accounts_without_a_finite_amount_or_a_code() {
        for (code, amount, message) in [
            ("BTC", "abc", "parse coinbase balance for account wallet-BTC-abc"),
            ("BTC", "inf", "parse coinbase balance for account wallet-BTC-inf"),
            ("BTC", "", "parse coinbase balance for account wallet-BTC-"),
            (" ", "1", "coinbase account wallet- -1 has no currency code"),
        ] {
            let accounts: Vec<Account> = serde_json::from_value(json!([account("wallet", code, amount)])).unwrap();
            assert_eq!(currency_balances(&accounts).unwrap_err().to_string(), message);
        }
    }
}
