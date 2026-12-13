use base64::{Engine, engine::general_purpose::STANDARD};
use p256::{SecretKey, elliptic_curve::Generate, pkcs8::LineEnding};
use serde_json::{Value, json};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

use crate::clients::coinbase::CoinbaseKey;

pub const KEY_NAME: &str = "organizations/org-1/apiKeys/key-1";
pub const UUID_KEY_NAME: &str = "0000000a-0000-4000-8000-00000000000b";
pub const OTHER_UUID_KEY_NAME: &str = "00000000-0000-4000-8000-000000000002";
pub const ED25519_SEED: [u8; 32] = [7; 32];
pub const ED25519_PUBLIC_KEY: [u8; 32] = [
    234, 74, 108, 99, 226, 156, 82, 10, 190, 245, 80, 123, 19, 46, 197, 249, 149, 71, 118, 174, 190, 190, 123, 146, 66,
    30, 234, 105, 20, 70, 210, 44,
];

pub fn private_pem() -> String {
    SecretKey::generate().to_sec1_pem(LineEnding::LF).unwrap().to_string()
}

/// A synthetic Ed25519 secret in the form Coinbase key files carry: base64 of the seed followed by the public key.
pub fn ed25519_secret() -> String {
    STANDARD.encode([ED25519_SEED, ED25519_PUBLIC_KEY].concat())
}

pub fn ed25519_key() -> CoinbaseKey {
    CoinbaseKey::parse(UUID_KEY_NAME.to_owned(), ed25519_secret()).unwrap()
}

pub fn key() -> CoinbaseKey {
    key_named(KEY_NAME)
}

pub fn key_named(name: &str) -> CoinbaseKey {
    CoinbaseKey::parse(name.to_owned(), private_pem()).unwrap()
}

pub fn account(kind: &str, code: &str, amount: &str) -> Value {
    json!({
        "id": format!("{kind}-{code}-{amount}"),
        "name": format!("{code} Wallet"),
        "type": kind,
        "currency": {"code": code, "name": format!("{code} Coin"), "type": if kind == "fiat" { "fiat" } else { "crypto" }},
        "balance": {"amount": amount, "currency": code},
    })
}

pub async fn mount_accounts(server: &MockServer, accounts: Value) {
    Mock::given(method("GET"))
        .and(path("/v2/accounts"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"pagination": {"next_uri": null}, "data": accounts})),
        )
        .mount(server)
        .await;
}

pub async fn mount_rejected_key_once(server: &MockServer) {
    Mock::given(method("GET"))
        .and(path("/v2/accounts"))
        .respond_with(
            ResponseTemplate::new(401)
                .set_body_json(json!({"errors": [{"id": "authentication_error", "message": "invalid api key"}]})),
        )
        .up_to_n_times(1)
        .mount(server)
        .await;
}

pub async fn mount_rates(server: &MockServer, rates: Value) {
    Mock::given(method("GET"))
        .and(path("/v2/exchange-rates"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": {"currency": "USD", "rates": rates}})))
        .mount(server)
        .await;
}
