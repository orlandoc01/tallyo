use serde_json::json;

use super::llm_classification;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

pub const API_KEY: &str = "test-api-key";
const BASE_PATH: &str = "/v1";

pub fn base_url(server: &MockServer) -> String {
    format!("{}{BASE_PATH}", server.uri())
}

pub async fn mount_models(server: &MockServer, ids: &[&str]) {
    let models = ids
        .iter()
        .map(|id| json!({"id": id, "object": "model"}))
        .collect::<Vec<_>>();
    Mock::given(method("GET"))
        .and(path(format!("{BASE_PATH}/models")))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"object": "list", "data": models})))
        .mount(server)
        .await;
}

pub async fn mount_chat_completion(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("POST"))
        .and(path(format!("{BASE_PATH}/chat/completions")))
        .respond_with(response)
        .mount(server)
        .await;
}

pub fn chat_completion(content: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "choices": [{"index": 0, "message": {"role": "assistant", "content": content}, "finish_reason": "stop"}],
    }))
}

pub fn classification(category_id: i64) -> ResponseTemplate {
    chat_completion(&llm_classification(category_id))
}

pub async fn sent_authorization(server: &MockServer) -> Vec<Option<String>> {
    server
        .received_requests()
        .await
        .unwrap_or_default()
        .iter()
        .map(|request| {
            request
                .headers
                .get("authorization")
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned)
        })
        .collect()
}
