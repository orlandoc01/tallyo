use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use jsonwebtoken::decode_header;
use serde_json::{Value, json};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{header, method, path, query_param, query_param_is_missing},
};

use super::coinbase::{
    Coinbase, CurrencyKind, ED25519_KEY_REJECTED, KEY_REJECTED, MAX_PAGES, NO_ACCOUNTS, NO_EXCHANGE_RATES,
    UNDECODABLE_RESPONSE, is_key_rejected,
};
use crate::{
    apierror::ApiError,
    testutil::coinbase_mock::{KEY_NAME, account, ed25519_key, key, mount_accounts},
};

async fn accounts_server(response: ResponseTemplate) -> (MockServer, Coinbase) {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/accounts"))
        .respond_with(response)
        .mount(&server)
        .await;
    let client = Coinbase::with_base_url(server.uri()).unwrap();
    (server, client)
}

fn page(next_uri: Value, accounts: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({"pagination": {"next_uri": next_uri}, "data": accounts}))
}

fn bearer_tokens(requests: &[wiremock::Request]) -> Vec<String> {
    requests
        .iter()
        .map(|request| {
            request.headers["authorization"]
                .to_str()
                .unwrap()
                .strip_prefix("Bearer ")
                .unwrap()
                .to_owned()
        })
        .collect()
}

fn uri_claim(token: &str) -> String {
    let payload = URL_SAFE_NO_PAD.decode(token.split('.').nth(1).unwrap()).unwrap();
    serde_json::from_slice::<Value>(&payload).unwrap()["uri"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[tokio::test]
async fn follows_next_uri_until_it_is_null_signing_each_page_for_the_bare_path() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/accounts"))
        .and(query_param("limit", "100"))
        .and(query_param_is_missing("starting_after"))
        .and(header("CB-VERSION", "2024-01-01"))
        .respond_with(page(
            json!("/v2/accounts?limit=100&starting_after=first"),
            json!([account("wallet", "BTC", "0.5")]),
        ))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v2/accounts"))
        .and(query_param("starting_after", "first"))
        .respond_with(page(
            Value::Null,
            json!([{"id": "bare", "type": "staking", "currency": {"code": "ETH"}, "balance": {"amount": "2"}}]),
        ))
        .expect(1)
        .mount(&server)
        .await;

    let accounts = Coinbase::with_base_url(format!("{}/", server.uri()))
        .unwrap()
        .accounts(&key())
        .await
        .unwrap();

    assert_eq!(
        accounts
            .iter()
            .map(|account| (account.kind.as_str(), account.balance.amount.as_str()))
            .collect::<Vec<_>>(),
        [("wallet", "0.5"), ("staking", "2")]
    );
    assert_eq!(accounts[1].name, None);
    assert_eq!(accounts[1].currency.kind, CurrencyKind::Crypto);
    let tokens = bearer_tokens(&server.received_requests().await.unwrap());
    assert_ne!(tokens[0], tokens[1]);
    assert_eq!(decode_header(&tokens[1]).unwrap().kid.as_deref(), Some(KEY_NAME));
    let signed_uri = format!("GET {}/v2/accounts", server.uri().trim_start_matches("http://"));
    assert_eq!(
        tokens.iter().map(|token| uri_claim(token)).collect::<Vec<_>>(),
        [signed_uri.clone(), signed_uri]
    );
}

#[tokio::test]
async fn an_empty_next_uri_ends_the_listing() {
    let (server, client) = accounts_server(page(json!(""), json!([account("wallet", "BTC", "1")]))).await;

    assert_eq!(client.accounts(&key()).await.unwrap().len(), 1);
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn refuses_a_next_page_that_is_not_the_accounts_path() {
    for next_uri in [
        "/v2/user",
        "/v2/accounts-other?limit=100",
        "https://example.com/v2/accounts",
    ] {
        let (_server, client) = accounts_server(page(json!(next_uri), json!([account("wallet", "BTC", "1")]))).await;

        assert_eq!(
            client.accounts(&key()).await.unwrap_err().to_string(),
            format!("coinbase returned an unexpected next page {next_uri:?}")
        );
    }
}

#[tokio::test]
async fn stops_at_the_page_cap() {
    let (server, client) = accounts_server(page(
        json!("/v2/accounts?starting_after=again"),
        json!([account("wallet", "BTC", "1")]),
    ))
    .await;

    assert_eq!(
        client.accounts(&key()).await.unwrap_err().to_string(),
        format!("coinbase accounts exceeded {MAX_PAGES} pages")
    );
    assert_eq!(server.received_requests().await.unwrap().len(), MAX_PAGES);
}

#[tokio::test]
async fn an_empty_account_list_is_an_error() {
    let server = MockServer::start().await;
    mount_accounts(&server, json!([])).await;

    let error = Coinbase::with_base_url(server.uri())
        .unwrap()
        .accounts(&key())
        .await
        .unwrap_err();
    assert_eq!(error.downcast_ref::<ApiError>().unwrap().message, NO_ACCOUNTS);
    assert!(!is_key_rejected(&error));
}

#[tokio::test]
async fn a_success_status_with_an_unexpected_body_is_an_error() {
    let incomplete = |field: &str| {
        let mut account = account("wallet", "BTC", "1");
        match field {
            "type" => account.as_object_mut().unwrap().remove("type"),
            "code" => account["currency"].as_object_mut().unwrap().remove("code"),
            _ => account["balance"].as_object_mut().unwrap().remove("amount"),
        };
        json!({"data": [account]}).to_string()
    };
    for body in [
        "{}".to_owned(),
        r#"{"errors":[{"id":"internal","message":"try again"}]}"#.to_owned(),
        "<html>maintenance</html>".to_owned(),
        incomplete("type"),
        incomplete("code"),
        incomplete("amount"),
    ] {
        let (_server, client) = accounts_server(ResponseTemplate::new(200).set_body_string(body.clone())).await;

        assert_eq!(
            client.accounts(&key()).await.unwrap_err().to_string(),
            UNDECODABLE_RESPONSE,
            "{body}"
        );
    }
}

#[tokio::test]
async fn only_an_authenticated_401_or_403_is_a_rejected_key_and_no_body_is_quoted() {
    for status in [401, 403] {
        let (_server, client) =
            accounts_server(ResponseTemplate::new(status).set_body_string("<html>secret detail</html>")).await;

        let error = client.accounts(&key()).await.unwrap_err();
        assert_eq!(error.downcast_ref::<ApiError>().unwrap().message, KEY_REJECTED);
        assert!(is_key_rejected(&error));

        let error = client.accounts(&ed25519_key()).await.unwrap_err();
        assert_eq!(error.downcast_ref::<ApiError>().unwrap().message, ED25519_KEY_REJECTED);
        assert!(is_key_rejected(&error));
    }

    let (_server, client) = accounts_server(ResponseTemplate::new(500).set_body_string("secret detail")).await;
    let error = client.accounts(&key()).await.unwrap_err();
    assert!(error.downcast_ref::<ApiError>().is_none());
    assert_eq!(format!("{error:#}"), "coinbase returned status 500");

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/exchange-rates"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;
    let error = Coinbase::with_base_url(server.uri())
        .unwrap()
        .usd_rates()
        .await
        .unwrap_err();
    assert!(error.downcast_ref::<ApiError>().is_none());
    assert_eq!(error.to_string(), "coinbase returned status 401");
}

#[tokio::test]
async fn rates_need_no_key_and_must_not_be_empty() {
    let rates_server = |rates: Value| async move {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v2/exchange-rates"))
            .and(query_param("currency", "USD"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"data": {"currency": "USD", "rates": rates}})),
            )
            .mount(&server)
            .await;
        server
    };

    let server = rates_server(json!({"BTC": "0.00002", "USD": "1.0", "BAD": "n/a"})).await;
    let rates = Coinbase::with_base_url(server.uri())
        .unwrap()
        .usd_rates()
        .await
        .unwrap();
    assert_eq!(rates.len(), 2);
    assert_eq!(rates["BTC"], 0.00002);
    let requests = server.received_requests().await.unwrap();
    assert!(!requests[0].headers.contains_key("authorization"));

    for unusable in [json!({}), json!({"BTC": "n/a", "ETH": ""})] {
        let server = rates_server(unusable).await;
        assert_eq!(
            Coinbase::with_base_url(server.uri())
                .unwrap()
                .usd_rates()
                .await
                .unwrap_err()
                .to_string(),
            NO_EXCHANGE_RATES
        );
    }
}

#[tokio::test]
async fn an_unknown_currency_type_decodes_as_other() {
    let mut collectible = account("wallet", "ART", "1");
    collectible["currency"]["type"] = json!("collectible");
    let (_server, client) = accounts_server(page(Value::Null, json!([collectible]))).await;

    assert_eq!(
        client.accounts(&key()).await.unwrap()[0].currency.kind,
        CurrencyKind::Other
    );
}

#[test]
fn bad_base_urls_are_rejected() {
    assert!(Coinbase::new().is_ok());
    assert!(Coinbase::with_base_url("not a url").is_err());
}
