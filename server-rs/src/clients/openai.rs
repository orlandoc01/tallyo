use std::{iter, time::Duration};

use anyhow::{Context, Result};
use reqwest::{Client, RequestBuilder};
use serde::{Deserialize, Serialize};

use super::llm::{GenerationOptions, fetch_json, http_client, list_models_request};
use crate::schema::LlmProvider;

const PROVIDER: LlmProvider = LlmProvider::OpenaiCompatible;
const NO_MESSAGE_CONTENT: &str = "openai-compatible response has no message content";
const DECODE_RESPONSE: &str = "decode openai-compatible response";
const DECODE_MODELS_RESPONSE: &str = "decode openai-compatible models response";
const SCHEMA_NAME: &str = "classifications";

pub(crate) async fn list_models(base_url: &str, api_key: Option<&str>) -> Result<Vec<String>> {
    let request = list_models_request(PROVIDER, base_url, "/models")?;
    let response: ModelsResponse =
        fetch_json(PROVIDER, authorized(request, api_key), api_key, DECODE_MODELS_RESPONSE).await?;
    Ok(response.data.into_iter().map(|model| model.id).collect())
}

fn authorized(request: RequestBuilder, api_key: Option<&str>) -> RequestBuilder {
    match api_key {
        Some(api_key) => request.bearer_auth(api_key),
        None => request,
    }
}

#[derive(Clone)]
pub struct OpenaiClient {
    base_url: String,
    model: String,
    api_key: Option<String>,
    pub(crate) options: GenerationOptions,
    http: Client,
}

impl OpenaiClient {
    pub(crate) fn new(
        base_url: impl Into<String>,
        model: impl Into<String>,
        api_key: Option<String>,
        options: GenerationOptions,
    ) -> Result<Self> {
        Ok(Self {
            base_url: base_url.into().trim_end_matches('/').to_owned(),
            model: model.into(),
            api_key,
            http: http_client(PROVIDER, Duration::from_secs(options.request_timeout_seconds))?,
            options,
        })
    }

    pub(crate) async fn generate(&self, system: &str, prompt: &str, schema: &serde_json::Value) -> Result<String> {
        let system_message = (!system.is_empty()).then_some(Message {
            role: "system",
            content: system,
        });
        let request = self
            .http
            .post(format!("{}/chat/completions", self.base_url))
            .json(&ChatRequest {
                model: &self.model,
                messages: system_message
                    .into_iter()
                    .chain(iter::once(Message {
                        role: "user",
                        content: prompt,
                    }))
                    .collect(),
                response_format: ResponseFormat {
                    kind: "json_schema",
                    json_schema: JsonSchema {
                        name: SCHEMA_NAME,
                        strict: true,
                        schema,
                    },
                },
                temperature: self.options.temperature,
                max_tokens: self.options.max_output_tokens,
            });
        let api_key = self.api_key.as_deref();
        let response: ChatResponse =
            fetch_json(PROVIDER, authorized(request, api_key), api_key, DECODE_RESPONSE).await?;
        response
            .choices
            .into_iter()
            .next()
            .and_then(|choice| choice.message.content)
            .context(NO_MESSAGE_CONTENT)
    }
}

#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: Vec<Message<'a>>,
    response_format: ResponseFormat<'a>,
    temperature: f64,
    max_tokens: u32,
}

#[derive(Serialize)]
struct Message<'a> {
    role: &'static str,
    content: &'a str,
}

#[derive(Serialize)]
struct ResponseFormat<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    json_schema: JsonSchema<'a>,
}

#[derive(Serialize)]
struct JsonSchema<'a> {
    name: &'static str,
    strict: bool,
    schema: &'a serde_json::Value,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: ChoiceMessage,
}

#[derive(Deserialize)]
struct ChoiceMessage {
    content: Option<String>,
}

#[derive(Deserialize)]
struct ModelsResponse {
    data: Vec<Model>,
}

#[derive(Deserialize)]
struct Model {
    id: String,
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{body_json, header, method, path},
    };

    use super::{
        DECODE_MODELS_RESPONSE, DECODE_RESPONSE, GenerationOptions, NO_MESSAGE_CONTENT, OpenaiClient, PROVIDER,
        list_models,
    };
    use crate::clients::llm::invalid_base_url;
    use crate::testutil::openai_mock::{
        API_KEY, base_url, chat_completion, mount_chat_completion, mount_models, sent_authorization,
    };

    fn client(base_url: impl Into<String>, api_key: Option<&str>) -> OpenaiClient {
        OpenaiClient::new(
            base_url,
            "qwen",
            api_key.map(str::to_owned),
            GenerationOptions::default(),
        )
        .unwrap()
    }

    async fn generate_error(server: &MockServer, api_key: Option<&str>) -> String {
        let error = client(base_url(server), api_key)
            .generate("", "ping", &json!({}))
            .await
            .unwrap_err();
        format!("{error:#}")
    }

    #[tokio::test]
    async fn sends_the_chat_completion_request_with_a_bearer_key() {
        let server = MockServer::start().await;
        let schema = json!({"type": "object", "properties": {"classifications": {"type": "array"}}});
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .and(header("authorization", format!("Bearer {API_KEY}")))
            .and(body_json(json!({
                "model": "qwen",
                "messages": [
                    {"role": "system", "content": "you categorize"},
                    {"role": "user", "content": "categorize this"}
                ],
                "response_format": {
                    "type": "json_schema",
                    "json_schema": {"name": "classifications", "strict": true, "schema": schema}
                },
                "temperature": 0.7,
                "max_tokens": 4096
            })))
            .respond_with(chat_completion("{\"classifications\":[]}"))
            .mount(&server)
            .await;
        let options = GenerationOptions {
            batch_size: 50,
            temperature: 0.7,
            max_output_tokens: 4096,
            request_timeout_seconds: 900,
        };

        assert_eq!(
            OpenaiClient::new(
                format!("{}/", base_url(&server)),
                "qwen",
                Some(API_KEY.to_owned()),
                options
            )
            .unwrap()
            .generate("you categorize", "categorize this", &schema)
            .await
            .unwrap(),
            "{\"classifications\":[]}"
        );
    }

    #[tokio::test]
    async fn omits_the_system_message_when_empty_and_the_bearer_header_without_a_key() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .and(body_json(json!({
                "model": "qwen",
                "messages": [{"role": "user", "content": "ping"}],
                "response_format": {
                    "type": "json_schema",
                    "json_schema": {"name": "classifications", "strict": true, "schema": {}}
                },
                "temperature": 0.1,
                "max_tokens": 2048
            })))
            .respond_with(chat_completion("{}"))
            .mount(&server)
            .await;

        assert_eq!(
            client(base_url(&server), None)
                .generate("", "ping", &json!({}))
                .await
                .unwrap(),
            "{}"
        );
        assert_eq!(sent_authorization(&server).await, [None]);
    }

    #[tokio::test]
    async fn missing_content_is_an_error() {
        for (body, message) in [
            (
                json!({"choices": [{"message": {"role": "assistant", "content": null}}]}),
                NO_MESSAGE_CONTENT.to_owned(),
            ),
            (
                json!({"choices": [{"message": {"role": "assistant"}}]}),
                NO_MESSAGE_CONTENT.to_owned(),
            ),
            (json!({"choices": []}), NO_MESSAGE_CONTENT.to_owned()),
            (
                json!({"object": "error"}),
                format!("{DECODE_RESPONSE}: missing field `choices`"),
            ),
            (
                json!({"choices": [{"message": {"content": [{"type": "text", "text": "{}"}]}}]}),
                format!("{DECODE_RESPONSE}: invalid type: sequence, expected a string"),
            ),
        ] {
            let server = MockServer::start().await;
            mount_chat_completion(&server, ResponseTemplate::new(200).set_body_json(body)).await;
            let error = generate_error(&server, None).await;
            assert!(error.starts_with(&message), "{error}");
        }
    }

    #[tokio::test]
    async fn a_key_echoed_in_a_malformed_reply_never_reaches_the_error() {
        let server = MockServer::start().await;
        let echo = json!({"choices": format!("Bearer {API_KEY}"), "data": format!("Bearer {API_KEY}")});
        mount_chat_completion(&server, ResponseTemplate::new(200).set_body_json(&echo)).await;
        Mock::given(method("GET"))
            .and(path("/v1/models"))
            .respond_with(ResponseTemplate::new(200).set_body_json(&echo))
            .mount(&server)
            .await;
        let models_error = list_models(&base_url(&server), Some(API_KEY)).await.unwrap_err();
        for (error, context) in [
            (generate_error(&server, Some(API_KEY)).await, DECODE_RESPONSE),
            (format!("{models_error:#}"), DECODE_MODELS_RESPONSE),
        ] {
            assert!(
                error.starts_with(&format!("{context}: invalid type: string \"Bearer [redacted]\"")),
                "{error}"
            );
            assert!(!error.contains(API_KEY), "{error}");
        }
    }

    #[tokio::test]
    async fn a_key_that_occurs_in_the_reply_leaves_the_reply_untouched() {
        let content = r#"{"classifications":[{"transaction_index":1,"category_id":1234,"confidence":"low"}]}"#;
        for api_key in ["low", "1234", "x", "llama"] {
            let server = MockServer::start().await;
            mount_chat_completion(
                &server,
                ResponseTemplate::new(200).set_body_json(json!({
                    "id": "chatcmpl-1234",
                    "created": 1234,
                    "choices": [{"index": 0, "message": {"role": "assistant", "content": content}}],
                    "usage": {"completion_tokens": 1234}
                })),
            )
            .await;
            mount_models(&server, &["llama-3.2-3b", "model-1234"]).await;

            assert_eq!(
                client(base_url(&server), Some(api_key))
                    .generate("", "ping", &json!({}))
                    .await
                    .unwrap(),
                content,
                "{api_key}"
            );
            assert_eq!(
                list_models(&base_url(&server), Some(api_key)).await.unwrap(),
                ["llama-3.2-3b", "model-1234"],
                "{api_key}"
            );
        }
    }

    #[tokio::test]
    async fn transport_errors_carry_neither_the_request_url_nor_the_key() {
        let server = MockServer::start().await;
        let unreachable = "http://127.0.0.1:1/v1";
        for error in [
            client(unreachable, Some(API_KEY))
                .generate("", "ping", &json!({}))
                .await
                .unwrap_err(),
            list_models(unreachable, Some(API_KEY)).await.unwrap_err(),
            list_models(&base_url(&server), Some("test\napi-key"))
                .await
                .unwrap_err(),
        ] {
            let error = format!("{error:#}");
            assert!(error.starts_with("openai-compatible http: "), "{error}");
            assert!(
                !error.contains("127.0.0.1") && !error.contains("/v1") && !error.contains("api-key"),
                "{error}"
            );
        }
    }

    #[tokio::test]
    async fn lists_model_ids_with_and_without_a_key() {
        let server = MockServer::start().await;
        mount_models(&server, &["qwen2.5:7b-instruct", "llama3"]).await;

        for url in [
            base_url(&server),
            format!("{}/", base_url(&server)),
            format!(" {} ", base_url(&server)),
        ] {
            assert_eq!(
                list_models(&url, Some(API_KEY)).await.unwrap(),
                ["qwen2.5:7b-instruct", "llama3"],
                "{url:?}"
            );
        }
        assert_eq!(list_models(&base_url(&server), None).await.unwrap().len(), 2);
        let bearer = Some(format!("Bearer {API_KEY}"));
        assert_eq!(
            sent_authorization(&server).await,
            [bearer.clone(), bearer.clone(), bearer, None]
        );

        assert_eq!(
            format!("{:#}", list_models(&server.uri(), None).await.unwrap_err()),
            "openai-compatible returned 404"
        );
        assert_eq!(
            list_models("llama:8080/v1", None).await.unwrap_err().to_string(),
            invalid_base_url(PROVIDER, "llama:8080/v1")
        );
        let with_credentials = base_url(&server).replace("http://", "http://user:pass@");
        assert_eq!(
            list_models(&with_credentials, Some(API_KEY))
                .await
                .unwrap_err()
                .to_string(),
            invalid_base_url(PROVIDER, &with_credentials)
        );
        assert_eq!(sent_authorization(&server).await.len(), 5);

        let malformed = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/models"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"models": []})))
            .mount(&malformed)
            .await;
        assert_eq!(
            list_models(&base_url(&malformed), None).await.unwrap_err().to_string(),
            DECODE_MODELS_RESPONSE
        );
    }
}
