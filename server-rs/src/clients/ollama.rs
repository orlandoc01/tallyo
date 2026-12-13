use std::time::Duration;

use anyhow::Result;
use reqwest::Client;
use serde::{Deserialize, Serialize};

use super::llm::{GenerationOptions, fetch_json, http_client, list_models_request};
use crate::schema::LlmProvider;

const PROVIDER: LlmProvider = LlmProvider::Ollama;

pub(crate) async fn list_models(base_url: &str) -> Result<Vec<String>> {
    let request = list_models_request(PROVIDER, base_url, "/api/tags")?;
    Ok(
        fetch_json::<TagsResponse>(PROVIDER, request, None, "decode Ollama tags response")
            .await?
            .models
            .into_iter()
            .map(|model| model.name)
            .collect(),
    )
}

#[derive(Clone)]
pub struct OllamaClient {
    base_url: String,
    model: String,
    think: bool,
    pub(crate) options: GenerationOptions,
    http: Client,
}

impl OllamaClient {
    pub(crate) fn new(
        base_url: impl Into<String>,
        model: impl Into<String>,
        think: bool,
        options: GenerationOptions,
    ) -> Result<Self> {
        Ok(Self {
            base_url: base_url.into().trim_end_matches('/').to_owned(),
            model: model.into(),
            think,
            http: http_client(PROVIDER, Duration::from_secs(options.request_timeout_seconds))?,
            options,
        })
    }

    pub(crate) async fn generate(&self, system: &str, prompt: &str, schema: &serde_json::Value) -> Result<String> {
        let request = self
            .http
            .post(format!("{}/api/generate", self.base_url))
            .json(&GenerateRequest {
                model: &self.model,
                system,
                prompt,
                stream: false,
                format: schema,
                think: self.think,
                options: GenerateOptions {
                    temperature: self.options.temperature,
                    num_predict: self.options.max_output_tokens,
                },
            });
        Ok(
            fetch_json::<GenerateResponse>(PROVIDER, request, None, "decode Ollama response")
                .await?
                .response,
        )
    }
}

#[derive(Serialize)]
struct GenerateRequest<'a> {
    model: &'a str,
    system: &'a str,
    prompt: &'a str,
    stream: bool,
    format: &'a serde_json::Value,
    think: bool,
    options: GenerateOptions,
}

#[derive(Serialize)]
struct GenerateOptions {
    temperature: f64,
    num_predict: u32,
}

#[derive(Deserialize)]
struct GenerateResponse {
    response: String,
}

#[derive(Deserialize)]
struct TagsResponse {
    models: Vec<TagModel>,
}

#[derive(Deserialize)]
struct TagModel {
    name: String,
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{body_json, method, path},
    };

    use super::{GenerationOptions, OllamaClient, PROVIDER, list_models};
    use crate::clients::llm::invalid_base_url;

    #[tokio::test]
    async fn sends_configured_generation_options() {
        let server = MockServer::start().await;
        let schema = json!({"type": "object", "properties": {"classifications": {"type": "array"}}});
        Mock::given(method("POST"))
            .and(path("/api/generate"))
            .and(body_json(json!({
                "model": "qwen",
                "system": "you categorize",
                "prompt": "categorize this",
                "stream": false,
                "format": schema,
                "think": false,
                "options": {"temperature": 0.1, "num_predict": 2048}
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"response": "{}", "done": true})))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/generate"))
            .and(body_json(json!({
                "model": "claude",
                "system": "you categorize",
                "prompt": "categorize this",
                "stream": false,
                "format": schema,
                "think": true,
                "options": {"temperature": 0.7, "num_predict": 4096}
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"response": "{\"classifications\":[]}"})))
            .mount(&server)
            .await;

        assert_eq!(
            OllamaClient::new(
                format!("{}/", server.uri()),
                "qwen",
                false,
                GenerationOptions::default()
            )
            .unwrap()
            .generate("you categorize", "categorize this", &schema)
            .await
            .unwrap(),
            "{}"
        );
        let options = GenerationOptions {
            batch_size: 50,
            temperature: 0.7,
            max_output_tokens: 4096,
            request_timeout_seconds: 900,
        };
        assert_eq!(
            OllamaClient::new(server.uri(), "claude", true, options)
                .unwrap()
                .generate("you categorize", "categorize this", &schema)
                .await
                .unwrap(),
            "{\"classifications\":[]}"
        );
    }

    #[tokio::test]
    async fn lists_model_names_and_surfaces_server_errors() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/tags"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "models": [{"name": "llama3:latest", "size": 1}, {"name": "qwen2.5:7b-instruct"}]
            })))
            .mount(&server)
            .await;
        assert_eq!(
            list_models(&format!(" {}/ ", server.uri())).await.unwrap(),
            ["llama3:latest", "qwen2.5:7b-instruct"]
        );

        let failing = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/tags"))
            .respond_with(ResponseTemplate::new(503).set_body_string("overloaded"))
            .mount(&failing)
            .await;
        assert_eq!(
            list_models(&failing.uri()).await.unwrap_err().to_string(),
            "ollama returned 503"
        );
        assert_eq!(
            list_models("ollama:11434").await.unwrap_err().to_string(),
            invalid_base_url(PROVIDER, "ollama:11434")
        );
        let unreachable = format!("{:#}", list_models("http://user:pass@127.0.0.1:1").await.unwrap_err());
        assert!(unreachable.starts_with("ollama http: "), "{unreachable}");
        assert!(!unreachable.contains("127.0.0.1"), "{unreachable}");

        let malformed = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/tags"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"version": "0.5.0"})))
            .mount(&malformed)
            .await;
        assert_eq!(
            list_models(&malformed.uri()).await.unwrap_err().to_string(),
            "decode Ollama tags response"
        );
    }

    #[tokio::test]
    async fn generate_errors_do_not_carry_the_request_url() {
        let client = OllamaClient::new(
            "http://user:pass@127.0.0.1:1",
            "qwen",
            false,
            GenerationOptions::default(),
        )
        .unwrap();
        let error = format!("{:#}", client.generate("", "", &json!({})).await.unwrap_err());
        assert!(error.starts_with("ollama http: "), "{error}");
        assert!(!error.contains("127.0.0.1"), "{error}");
    }
}
