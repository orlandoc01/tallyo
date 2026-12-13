use serde::{Deserialize, Serialize};

use crate::{clients::llm::GenerationOptions, schema::LlmProvider};

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct OllamaConfig {
    pub url: Option<String>,
    pub model: String,
    pub think: bool,
    #[serde(flatten)]
    pub generation: GenerationOptions,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct OpenaiCompatibleConfig {
    pub url: Option<String>,
    pub model: String,
    pub api_key: Option<String>,
    #[serde(flatten)]
    pub generation: GenerationOptions,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct LlmConfig {
    #[serde(default, skip_serializing_if = "Option::is_none", with = "provider_serde")]
    pub provider: Option<Provider>,
    pub ollama: OllamaConfig,
    pub openai_compatible: OpenaiCompatibleConfig,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Provider {
    Known(LlmProvider),
    Unknown(String),
}

mod provider_serde {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::Provider;

    pub(super) fn serialize<S>(provider: &Option<Provider>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        provider
            .as_ref()
            .map(|provider| match provider {
                Provider::Known(provider) => provider.to_string().to_lowercase(),
                Provider::Unknown(provider) => provider.clone(),
            })
            .serialize(serializer)
    }

    pub(super) fn deserialize<'de, D>(deserializer: D) -> Result<Option<Provider>, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ok(Option::<String>::deserialize(deserializer)?.map(|value| {
            value
                .to_uppercase()
                .parse()
                .map(Provider::Known)
                .unwrap_or(Provider::Unknown(value))
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::{LlmConfig, OllamaConfig, OpenaiCompatibleConfig, Provider};
    use crate::{clients::llm::GenerationOptions, schema::LlmProvider};

    #[test]
    fn round_trips_ollama_configuration() {
        let config: LlmConfig =
            serde_json::from_str(r#"{"provider":"ollama","ollama":{"url":"http://localhost:11434","model":"llama3"}}"#)
                .unwrap();

        assert_eq!(
            config,
            LlmConfig {
                provider: Some(Provider::Known(LlmProvider::Ollama)),
                ollama: OllamaConfig {
                    url: Some("http://localhost:11434".to_owned()),
                    model: "llama3".to_owned(),
                    think: false,
                    generation: GenerationOptions::default(),
                },
                openai_compatible: OpenaiCompatibleConfig::default(),
            }
        );
        let config: LlmConfig = serde_json::from_str(
            r#"{"provider":"ollama","ollama":{"url":"http://localhost:11434","model":"llama3","batch_size":50,"think":true,"temperature":0.5,"max_output_tokens":4096,"request_timeout_seconds":900}}"#,
        )
        .unwrap();
        assert!(config.ollama.think);
        assert_eq!(
            config.ollama.generation,
            GenerationOptions {
                batch_size: 50,
                temperature: 0.5,
                max_output_tokens: 4096,
                request_timeout_seconds: 900,
            }
        );
    }

    #[test]
    fn round_trips_openai_compatible_configuration() {
        let config: LlmConfig = serde_json::from_str(
            r#"{"provider":"openai_compatible","openai_compatible":{"url":"http://llama:8080/v1","model":"llama3","api_key":"test-api-key","batch_size":50}}"#,
        )
        .unwrap();

        assert_eq!(
            config,
            LlmConfig {
                provider: Some(Provider::Known(LlmProvider::OpenaiCompatible)),
                ollama: OllamaConfig::default(),
                openai_compatible: OpenaiCompatibleConfig {
                    url: Some("http://llama:8080/v1".to_owned()),
                    model: "llama3".to_owned(),
                    api_key: Some("test-api-key".to_owned()),
                    generation: GenerationOptions {
                        batch_size: 50,
                        ..Default::default()
                    },
                },
            }
        );
        assert_eq!(
            serde_json::from_str::<LlmConfig>(&serde_json::to_string(&config).unwrap()).unwrap(),
            config
        );
    }

    #[test]
    fn serializes_database_provider_names_and_preserves_unknown_providers() {
        let config = LlmConfig {
            provider: Some(Provider::Known(LlmProvider::Ollama)),
            ..Default::default()
        };
        assert_eq!(
            serde_json::to_string(&config).unwrap(),
            r#"{"provider":"ollama","ollama":{"url":null,"model":"","think":false,"batch_size":5,"temperature":0.1,"max_output_tokens":2048,"request_timeout_seconds":300},"openai_compatible":{"url":null,"model":"","api_key":null,"batch_size":5,"temperature":0.1,"max_output_tokens":2048,"request_timeout_seconds":300}}"#
        );
        assert_eq!(
            serde_json::from_str::<LlmConfig>(r#"{"provider":"unknown"}"#)
                .unwrap()
                .provider,
            Some(Provider::Unknown("unknown".to_owned()))
        );
        assert_eq!(
            serde_json::from_str::<LlmConfig>(r#"{"provider":null}"#)
                .unwrap()
                .provider,
            None
        );
    }
}
