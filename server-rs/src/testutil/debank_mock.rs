use std::time::Duration;

use serde_json::json;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path, query_param},
};

const BALANCE_LIST: &str = "/token/balance_list";

pub async fn mount_wallet(server: &MockServer, tokens: serde_json::Value, projects: serde_json::Value) {
    mount(server, BALANCE_LIST, tokens).await;
    mount(server, "/portfolio/project_list", projects).await;
}

pub async fn mount(server: &MockServer, endpoint: &str, data: serde_json::Value) {
    mock(endpoint, None, data, Duration::default()).mount(server).await;
}

pub async fn mount_delayed(server: &MockServer, endpoint: &str, data: serde_json::Value, delay: Duration) {
    mock(endpoint, None, data, delay).mount(server).await;
}

pub async fn mount_once(server: &MockServer, endpoint: &str, data: serde_json::Value) {
    mock(endpoint, None, data, Duration::default())
        .up_to_n_times(1)
        .mount(server)
        .await;
}

pub async fn mount_chain_tokens(server: &MockServer, chain_id: &str, tokens: serde_json::Value) {
    mock(BALANCE_LIST, Some(chain_id), tokens, Duration::default())
        .mount(server)
        .await;
}

pub async fn mount_chain_tokens_once(server: &MockServer, chain_id: &str, tokens: serde_json::Value) {
    mock(BALANCE_LIST, Some(chain_id), tokens, Duration::default())
        .up_to_n_times(1)
        .mount(server)
        .await;
}

fn mock(endpoint: &str, maybe_chain_id: Option<&str>, data: serde_json::Value, delay: Duration) -> Mock {
    let request = Mock::given(method("GET")).and(path(endpoint));
    let response = ResponseTemplate::new(200)
        .set_delay(delay)
        .set_body_json(json!({"data": data, "error_code": 0}));
    match maybe_chain_id {
        Some(chain_id) => request.and(query_param("chain", chain_id)).respond_with(response),
        None => request.respond_with(response),
    }
}
