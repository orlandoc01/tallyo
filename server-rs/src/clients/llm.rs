use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail, ensure};
use reqwest::{Client, RequestBuilder};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use url::Url;

use crate::schema::LlmProvider;

pub(crate) const BATCH_SIZE_RANGE: &str = "batch size must be between 1 and 200";
const TEMPERATURE_RANGE: &str = "temperature must be between 0.0 and 2.0";
const MAX_OUTPUT_TOKENS_RANGE: &str = "max output tokens must be between 64 and 65535";
const REQUEST_TIMEOUT_RANGE: &str = "request timeout must be between 10 and 3600 seconds";
const OUTPUT_BUDGET_TOO_SMALL: &str = "max output tokens must be at least 20 per transaction in a batch";

const OUTPUT_TOKENS_PER_TRANSACTION: usize = 20;
const LIST_MODELS_TIMEOUT: Duration = Duration::from_secs(10);
const REDACTED: &str = "[redacted]";

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct GenerationOptions {
    pub batch_size: usize,
    pub temperature: f64,
    pub max_output_tokens: u32,
    pub request_timeout_seconds: u64,
}

impl Default for GenerationOptions {
    fn default() -> Self {
        Self {
            batch_size: 5,
            temperature: 0.1,
            max_output_tokens: 2048,
            request_timeout_seconds: 300,
        }
    }
}

impl GenerationOptions {
    pub(crate) fn validate(&self) -> Result<()> {
        ensure!((1..=200).contains(&self.batch_size), BATCH_SIZE_RANGE);
        ensure!((0.0..=2.0).contains(&self.temperature), TEMPERATURE_RANGE);
        ensure!((64..=65535).contains(&self.max_output_tokens), MAX_OUTPUT_TOKENS_RANGE);
        ensure!(
            (10..=3600).contains(&self.request_timeout_seconds),
            REQUEST_TIMEOUT_RANGE
        );
        ensure!(
            self.max_output_tokens as usize >= self.batch_size * OUTPUT_TOKENS_PER_TRANSACTION,
            OUTPUT_BUDGET_TOO_SMALL
        );
        Ok(())
    }
}

pub(crate) fn provider_name(provider: LlmProvider) -> &'static str {
    match provider {
        LlmProvider::Ollama => "ollama",
        LlmProvider::OpenaiCompatible => "openai-compatible",
    }
}

pub(crate) fn validate_base_url(provider: LlmProvider, url: &str) -> Result<()> {
    let valid = Url::parse(url).is_ok_and(|parsed| {
        parsed.host_str().is_some()
            && matches!(parsed.scheme(), "http" | "https")
            && parsed.query().is_none()
            && parsed.fragment().is_none()
            && (provider == LlmProvider::Ollama || (parsed.username().is_empty() && parsed.password().is_none()))
    });
    ensure!(valid, invalid_base_url(provider, url));
    Ok(())
}

pub(crate) fn invalid_base_url(provider: LlmProvider, url: &str) -> String {
    let forbidden = match provider {
        LlmProvider::Ollama => "query or fragment",
        LlmProvider::OpenaiCompatible => "credentials, query or fragment",
    };
    format!(
        "invalid {} url {url:?}: must be an absolute http(s) URL without {forbidden}",
        provider_name(provider)
    )
}

fn provider_title(provider: LlmProvider) -> &'static str {
    match provider {
        LlmProvider::Ollama => "Ollama",
        LlmProvider::OpenaiCompatible => "OpenAI-compatible",
    }
}

pub(super) fn http_client(provider: LlmProvider, timeout: Duration) -> Result<Client> {
    Client::builder()
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .with_context(|| format!("build {} HTTP client", provider_title(provider)))
}

pub(super) fn list_models_request(provider: LlmProvider, base_url: &str, path: &str) -> Result<RequestBuilder> {
    let base_url = base_url.trim();
    validate_base_url(provider, base_url)?;
    Ok(http_client(provider, LIST_MODELS_TIMEOUT)?.get(format!("{}{path}", base_url.trim_end_matches('/'))))
}

pub(super) async fn fetch_json<T: DeserializeOwned>(
    provider: LlmProvider,
    request: RequestBuilder,
    secret: Option<&str>,
    decode_context: &'static str,
) -> Result<T> {
    let name = provider_name(provider);
    let response = request
        .send()
        .await
        .map_err(reqwest::Error::without_url)
        .with_context(|| format!("{name} http"))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .with_context(|| format!("read {} response", provider_title(provider)))?;
    if !status.is_success() {
        tracing::warn!(
            status = status.as_u16(),
            body = redact(body, secret),
            "{name} error response"
        );
        bail!("{name} returned {}", status.as_u16());
    }
    serde_json::from_str(&body).map_err(|error| anyhow!(redact(error.to_string(), secret)).context(decode_context))
}

// Also matches the JSON-escaped spelling, which is how an echoed secret appears inside a JSON body or a serde error.
fn redact(text: String, secret: Option<&str>) -> String {
    let Some(secret) = secret.filter(|secret| !secret.is_empty()) else {
        return text;
    };
    let quoted = serde_json::Value::from(secret).to_string();
    let escaped = quoted
        .strip_prefix('"')
        .and_then(|quoted| quoted.strip_suffix('"'))
        .unwrap_or(secret);
    text.replace(escaped, REDACTED).replace(secret, REDACTED)
}

#[cfg(test)]
mod tests {
    use super::{GenerationOptions, invalid_base_url, redact, validate_base_url};
    use crate::schema::LlmProvider;

    #[test]
    fn rejects_base_urls_with_query_or_fragment() {
        assert!(validate_base_url(LlmProvider::Ollama, "http://ollama:11434").is_ok());
        assert!(validate_base_url(LlmProvider::Ollama, "http://ollama:11434/admin?").is_err());
        assert!(validate_base_url(LlmProvider::Ollama, "http://ollama:11434/#frag").is_err());
        assert!(validate_base_url(LlmProvider::Ollama, "ftp://ollama:11434").is_err());
        assert_eq!(
            validate_base_url(LlmProvider::Ollama, "ollama:11434")
                .unwrap_err()
                .to_string(),
            "invalid ollama url \"ollama:11434\": must be an absolute http(s) URL without query or fragment"
        );
        assert_eq!(
            invalid_base_url(LlmProvider::OpenaiCompatible, "llama:8080/v1"),
            "invalid openai-compatible url \"llama:8080/v1\": must be an absolute http(s) URL without credentials, query or fragment"
        );
    }

    #[test]
    fn only_ollama_base_urls_may_carry_credentials() {
        for url in ["http://user:pass@llama:8080/v1", "http://user@llama:8080/v1"] {
            assert!(validate_base_url(LlmProvider::Ollama, url).is_ok());
            assert_eq!(
                validate_base_url(LlmProvider::OpenaiCompatible, url)
                    .unwrap_err()
                    .to_string(),
                invalid_base_url(LlmProvider::OpenaiCompatible, url)
            );
        }
        assert!(validate_base_url(LlmProvider::OpenaiCompatible, "http://llama:8080/v1").is_ok());
    }

    #[test]
    fn redacts_the_secret_from_response_bodies() {
        assert_eq!(
            redact("invalid key test-api-key".to_owned(), Some("test-api-key")),
            "invalid key [redacted]"
        );
        assert_eq!(
            redact(r#"{"error":"bad key te\"st\\key"}"#.to_owned(), Some(r#"te"st\key"#)),
            r#"{"error":"bad key [redacted]"}"#
        );
        assert_eq!(
            redact(r#"bad key te"st\key"#.to_owned(), Some(r#"te"st\key"#)),
            "bad key [redacted]"
        );
        assert_eq!(redact("overloaded".to_owned(), Some("")), "overloaded");
        assert_eq!(redact("overloaded".to_owned(), None), "overloaded");
    }

    #[test]
    fn validates_generation_option_ranges() {
        assert!(GenerationOptions::default().validate().is_ok());
        let cases = [
            (
                GenerationOptions {
                    batch_size: 0,
                    ..Default::default()
                },
                super::BATCH_SIZE_RANGE,
            ),
            (
                GenerationOptions {
                    temperature: 3.0,
                    ..Default::default()
                },
                super::TEMPERATURE_RANGE,
            ),
            (
                GenerationOptions {
                    max_output_tokens: 10,
                    ..Default::default()
                },
                super::MAX_OUTPUT_TOKENS_RANGE,
            ),
            (
                GenerationOptions {
                    request_timeout_seconds: 5,
                    ..Default::default()
                },
                super::REQUEST_TIMEOUT_RANGE,
            ),
            (
                GenerationOptions {
                    batch_size: 100,
                    max_output_tokens: 1000,
                    ..Default::default()
                },
                super::OUTPUT_BUDGET_TOO_SMALL,
            ),
        ];
        for (options, message) in cases {
            assert_eq!(options.validate().unwrap_err().to_string(), message);
        }
    }
}
