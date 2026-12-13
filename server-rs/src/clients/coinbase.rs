use std::{collections::HashMap, time::Duration};

use anyhow::{Context, Result};
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use url::Url;

use crate::apierror::ApiError;

pub use super::coinbase_key::{
    CoinbaseKey, CoinbaseKeyName, CoinbasePrivateKey, INVALID_KEY_NAME, INVALID_PRIVATE_KEY,
};

pub const KEY_REJECTED: &str = "Coinbase rejected the API key: check that it is still active and has view permission";
pub const ED25519_KEY_REJECTED: &str = "Coinbase rejected the API key: check that it is still active and has view permission. Coinbase documents ECDSA keys for this API, so an Ed25519 key may not be accepted";
pub const NO_ACCOUNTS: &str = "Coinbase returned no accounts for this API key";
pub(super) const NO_EXCHANGE_RATES: &str = "coinbase returned no usable exchange rates";
pub(super) const UNDECODABLE_RESPONSE: &str = "decode Coinbase response";

const BASE_URL: &str = "https://api.coinbase.com";
const API_VERSION: &str = "2024-01-01";
const TIMEOUT_SECONDS: u64 = 15;
const ACCOUNTS_PATH: &str = "/v2/accounts";
const EXCHANGE_RATES_URI: &str = "/v2/exchange-rates?currency=USD";
const PAGE_LIMIT: usize = 100;
pub(super) const MAX_PAGES: usize = 100;

#[derive(Clone)]
pub struct Coinbase {
    http: Client,
    base_url: String,
    host: String,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CurrencyKind {
    Fiat,
    #[default]
    Crypto,
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Account {
    pub id: String,
    pub name: Option<String>,
    #[serde(rename = "type")]
    pub kind: String,
    pub currency: Currency,
    pub balance: Balance,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Currency {
    pub code: String,
    pub name: Option<String>,
    #[serde(rename = "type", default)]
    pub kind: CurrencyKind,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Balance {
    pub amount: String,
}

#[derive(Deserialize)]
struct AccountsPage {
    data: Vec<Account>,
    pagination: Option<Pagination>,
}

#[derive(Deserialize)]
struct Pagination {
    next_uri: Option<String>,
}

#[derive(Deserialize)]
struct ExchangeRatesResponse {
    data: ExchangeRates,
}

#[derive(Deserialize)]
struct ExchangeRates {
    rates: HashMap<String, String>,
}

pub fn is_key_rejected(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<ApiError>()
        .is_some_and(|error| [KEY_REJECTED, ED25519_KEY_REJECTED].contains(&error.message.as_str()))
}

impl Coinbase {
    pub fn new() -> Result<Self> {
        Self::with_base_url(BASE_URL)
    }

    pub fn with_base_url(base_url: impl Into<String>) -> Result<Self> {
        let base_url = base_url.into().trim_end_matches('/').to_owned();
        let url = Url::parse(&base_url).context("parse Coinbase base URL")?;
        let host = url.host_str().context("Coinbase base URL has no host")?;
        Ok(Self {
            http: Client::builder()
                .timeout(Duration::from_secs(TIMEOUT_SECONDS))
                .build()
                .context("build Coinbase HTTP client")?,
            host: url
                .port()
                .map_or_else(|| host.to_owned(), |port| format!("{host}:{port}")),
            base_url,
        })
    }

    pub async fn accounts(&self, key: &CoinbaseKey) -> Result<Vec<Account>> {
        let mut accounts = Vec::new();
        let mut maybe_uri = Some(format!("{ACCOUNTS_PATH}?limit={PAGE_LIMIT}"));
        for _ in 0..MAX_PAGES {
            let Some(uri) = maybe_uri.take() else {
                break;
            };
            anyhow::ensure!(
                path_of(&uri) == ACCOUNTS_PATH,
                "coinbase returned an unexpected next page {uri:?}"
            );
            let page = self.get::<AccountsPage>(&uri, Some(key)).await?;
            accounts.extend(page.data);
            maybe_uri = page
                .pagination
                .and_then(|pagination| pagination.next_uri)
                .filter(|uri| !uri.is_empty());
        }
        anyhow::ensure!(maybe_uri.is_none(), "coinbase accounts exceeded {MAX_PAGES} pages");
        anyhow::ensure!(!accounts.is_empty(), ApiError::bad_input(NO_ACCOUNTS));
        Ok(accounts)
    }

    /// Units of each currency one US dollar buys, keyed by currency code.
    pub async fn usd_rates(&self) -> Result<HashMap<String, f64>> {
        let rates: HashMap<String, f64> = self
            .get::<ExchangeRatesResponse>(EXCHANGE_RATES_URI, None)
            .await?
            .data
            .rates
            .into_iter()
            .filter_map(|(code, rate)| rate.trim().parse().ok().map(|rate| (code, rate)))
            .collect();
        anyhow::ensure!(!rates.is_empty(), NO_EXCHANGE_RATES);
        Ok(rates)
    }

    async fn get<T: DeserializeOwned>(&self, uri: &str, maybe_key: Option<&CoinbaseKey>) -> Result<T> {
        let request = self
            .http
            .get(format!("{}{uri}", self.base_url))
            .header("CB-VERSION", API_VERSION);
        let request = match maybe_key {
            Some(key) => request.bearer_auth(key.jwt(&self.host, path_of(uri))?),
            None => request,
        };
        let response = request.send().await.context("coinbase request")?;
        match (response.status(), maybe_key) {
            (StatusCode::OK, _) => {
                let body = response.text().await.context("read Coinbase response")?;
                serde_json::from_str(&body).context(UNDECODABLE_RESPONSE)
            }
            (StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN, Some(key)) if key.private_key.is_ed25519() => {
                Err(ApiError::bad_input(ED25519_KEY_REJECTED).into())
            }
            (StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN, Some(_)) => {
                Err(ApiError::bad_input(KEY_REJECTED).into())
            }
            (status, _) => anyhow::bail!("coinbase returned status {}", status.as_u16()),
        }
    }
}

fn path_of(uri: &str) -> &str {
    uri.split_once('?').map_or(uri, |(path, _)| path)
}
