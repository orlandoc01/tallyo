use std::{net::IpAddr, str::FromStr};

use anyhow::{Result, anyhow, bail, ensure};
use chrono_tz::Tz;
use url::Url;

use crate::{
    apierror::ApiError,
    clients::llm::{provider_name, validate_base_url},
    middleware::client_ip::parse_trusted_proxy_cidrs,
    schema::LlmProvider,
    transactions::{LlmProviderSettings, LlmSettings},
};

use super::{EmailConfig, LlmConfig, LocaleConfig, McpConfig, Provider, Sections, SecurityConfig, WebAuthnConfig};

const AUTH_METHOD_REQUIRED: &str =
    "at least one auth method required: configure MASTER_PASSWORD or enable google, email, or passkey";
const DISABLE_ALL_AUTH_ISSUER: &str = "DISABLE_ALL_AUTH is only allowed with a localhost http oauth_issuer_url";
const OAUTH_ISSUER_REQUIRED: &str = "oauth auth methods require oauth_issuer_url to be configured";
const OAUTH_REDIRECT_REQUIRED: &str = "oauth auth methods require at least one frontend_redirect_uris value";
const OAUTH_LIFETIME_REQUIRED: &str = "access_token_lifetime and refresh_token_lifetime must be greater than zero";
const TIMEZONE_REQUIRED: &str = "timezone is required";
const SMTP_HOST_REQUIRED: &str = "smtp host is required when email sign-in is enabled";

pub(super) fn validate_runtime_config(config: &Sections) -> Result<()> {
    let auth = &config.auth.fields;
    if config.auth.stored && !config.auth.enabled {
        validate_disable_all_auth_issuer(&auth.oauth_issuer_url)?;
    }
    if !config.setup_complete.enabled {
        return Ok(());
    }
    if auth.master_password.is_none() && !config.oauth_enabled() {
        return Err(ApiError::bad_input(AUTH_METHOD_REQUIRED).into());
    }
    if !config.oauth_enabled() {
        return Ok(());
    }
    ensure!(
        !auth.oauth_issuer_url.is_empty(),
        ApiError::bad_input(OAUTH_ISSUER_REQUIRED)
    );
    ensure!(
        !auth.frontend_redirect_uris.is_empty(),
        ApiError::bad_input(OAUTH_REDIRECT_REQUIRED)
    );
    ensure!(
        !auth.access_token_lifetime().is_zero() && !auth.refresh_token_lifetime().is_zero(),
        ApiError::bad_input(OAUTH_LIFETIME_REQUIRED)
    );
    Ok(())
}

pub(super) fn validate_disable_all_auth_issuer(issuer: &str) -> Result<()> {
    if issuer.is_empty() {
        return Ok(());
    }
    let parsed = Url::parse(issuer).map_err(|error| anyhow!("parse oauth_issuer_url: {error}"))?;
    ensure!(
        parsed.scheme() == "http" && is_localhost(parsed.host_str().unwrap_or_default()),
        ApiError::bad_input(DISABLE_ALL_AUTH_ISSUER)
    );
    Ok(())
}

fn is_localhost(host: &str) -> bool {
    host == "localhost" || IpAddr::from_str(host).is_ok_and(|address| address.is_loopback())
}

impl LocaleConfig {
    pub(crate) fn validate(&self, _: bool) -> Result<()> {
        let timezone = self.timezone.trim();
        ensure!(!timezone.is_empty(), ApiError::bad_input(TIMEZONE_REQUIRED));
        Tz::from_str(timezone)
            .map_err(|_| ApiError::public(anyhow!("load locale timezone: unknown time zone {timezone}")))?;
        Ok(())
    }
}

impl SecurityConfig {
    pub(crate) fn validate(&self, _: bool) -> Result<()> {
        parse_trusted_proxy_cidrs(&self.trusted_proxy_cidrs).map_err(ApiError::public)?;
        Ok(())
    }
}

impl EmailConfig {
    pub(crate) fn validate(&self, enabled: bool) -> Result<()> {
        ensure!(
            !enabled || self.smtp_host.as_deref().is_some_and(|host| !host.trim().is_empty()),
            ApiError::bad_input(SMTP_HOST_REQUIRED)
        );
        Ok(())
    }
}

impl WebAuthnConfig {
    pub(crate) fn validate(&self, enabled: bool) -> Result<()> {
        if !enabled {
            return Ok(());
        }
        if let Some(rp_id) = self.webauthn_rp_id.as_deref()
            && (!rp_id.is_empty()
                && Url::parse(&format!("https://{rp_id}"))
                    .ok()
                    .and_then(|parsed| parsed.host_str().map(str::to_owned))
                    .as_deref()
                    != Some(rp_id))
        {
            return Err(ApiError::bad_input(format!(
                "invalid webauthn_rp_id {rp_id:?}: use a valid bare hostname without scheme or port"
            ))
            .into());
        }
        for origin in &self.webauthn_rp_origins {
            let valid =
                Url::parse(origin).is_ok_and(|parsed| !parsed.scheme().is_empty() && parsed.host_str().is_some());
            ensure!(
                valid,
                ApiError::bad_input(format!(
                    "invalid webauthn_rp_origins entry {origin:?}: must be an absolute URL"
                ))
            );
        }
        Ok(())
    }
}

impl LlmConfig {
    pub(crate) fn validate(&self, enabled: bool) -> Result<()> {
        if enabled {
            self.settings()?;
        }
        Ok(())
    }

    pub(crate) fn settings(&self) -> Result<LlmSettings> {
        let provider = match &self.provider {
            Some(Provider::Unknown(provider)) => bail!("unknown llm provider {provider:?}"),
            Some(Provider::Known(provider)) => *provider,
            None => LlmProvider::Ollama,
        };
        let (url, model, generation, provider_settings) = match provider {
            LlmProvider::Ollama => (
                &self.ollama.url,
                &self.ollama.model,
                &self.ollama.generation,
                LlmProviderSettings::Ollama {
                    think: self.ollama.think,
                },
            ),
            LlmProvider::OpenaiCompatible => (
                &self.openai_compatible.url,
                &self.openai_compatible.model,
                &self.openai_compatible.generation,
                LlmProviderSettings::OpenaiCompatible {
                    api_key: self
                        .openai_compatible
                        .api_key
                        .clone()
                        .filter(|api_key| !api_key.is_empty()),
                },
            ),
        };
        let url = url.as_deref().unwrap_or_default().trim();
        ensure!(!url.is_empty(), ApiError::bad_input(llm_url_required(provider)));
        validate_base_url(provider, url).map_err(|error| ApiError::bad_input(error.to_string()))?;
        let model = model.trim();
        ensure!(!model.is_empty(), ApiError::bad_input(llm_model_required(provider)));
        generation
            .validate()
            .map_err(|error| ApiError::bad_input(error.to_string()))?;
        Ok(LlmSettings {
            url: url.to_owned(),
            model: model.to_owned(),
            generation: generation.clone(),
            provider: provider_settings,
        })
    }
}

pub(crate) fn llm_url_required(provider: LlmProvider) -> String {
    let name = provider_name(provider);
    format!("{name} url is required when the {name} provider is enabled")
}

pub(crate) fn llm_model_required(provider: LlmProvider) -> String {
    let name = provider_name(provider);
    format!("{name} model is required when the {name} provider is enabled")
}

impl McpConfig {
    pub(crate) fn normalize(&self) -> Result<Self> {
        let dynamic_redirect_hosts = self
            .dynamic_redirect_hosts
            .iter()
            .map(|host| host.trim().to_lowercase())
            .filter(|host| !host.is_empty())
            .map(|host| {
                ensure!(
                    !host.contains(['/', ':']),
                    ApiError::bad_input(format!(
                        "invalid dynamic redirect host {host:?}: use a bare hostname without scheme, path, or port"
                    ))
                );
                Ok(host)
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self { dynamic_redirect_hosts })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        EmailConfig, McpConfig, Sections, WebAuthnConfig, llm_model_required, llm_url_required,
        validate_disable_all_auth_issuer, validate_runtime_config,
    };
    use crate::{
        admin::{LlmConfig, LocaleConfig, OllamaConfig, OpenaiCompatibleConfig, Provider, Section, SecurityConfig},
        clients::llm::{BATCH_SIZE_RANGE, GenerationOptions, invalid_base_url},
        schema::LlmProvider,
    };

    #[test]
    fn validates_runtime_configuration_requirements() {
        let complete = Sections {
            setup_complete: Section {
                enabled: true,
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(
            validate_runtime_config(&complete).unwrap_err().to_string(),
            super::AUTH_METHOD_REQUIRED
        );
        assert!(validate_runtime_config(&Sections::default()).is_ok());
    }

    #[test]
    fn email_requires_an_smtp_host_only_when_enabled() {
        assert!(EmailConfig::default().validate(false).is_ok());
        assert_eq!(
            EmailConfig::default().validate(true).unwrap_err().to_string(),
            super::SMTP_HOST_REQUIRED
        );
        assert_eq!(
            EmailConfig {
                smtp_host: Some("  ".to_owned()),
                ..Default::default()
            }
            .validate(true)
            .unwrap_err()
            .to_string(),
            super::SMTP_HOST_REQUIRED
        );
        assert!(
            EmailConfig {
                smtp_host: Some("smtp.example".to_owned()),
                ..Default::default()
            }
            .validate(true)
            .is_ok()
        );
    }

    #[test]
    fn validates_each_config_section() {
        assert_eq!(
            LocaleConfig::default().validate(false).unwrap_err().to_string(),
            super::TIMEZONE_REQUIRED
        );
        assert_eq!(
            LocaleConfig {
                timezone: "Not/AZone".to_owned(),
            }
            .validate(false)
            .unwrap_err()
            .to_string(),
            "load locale timezone: unknown time zone Not/AZone"
        );
        assert!(
            LocaleConfig {
                timezone: "America/Los_Angeles".to_owned(),
            }
            .validate(false)
            .is_ok()
        );

        assert!(
            WebAuthnConfig {
                webauthn_rp_id: Some("example.com:8080".to_owned()),
                ..Default::default()
            }
            .validate(false)
            .is_ok()
        );
        assert_eq!(
            WebAuthnConfig {
                webauthn_rp_id: Some("example.com:8080".to_owned()),
                ..Default::default()
            }
            .validate(true)
            .unwrap_err()
            .to_string(),
            "invalid webauthn_rp_id \"example.com:8080\": use a valid bare hostname without scheme or port"
        );
        assert_eq!(
            LlmConfig::default().validate(true).unwrap_err().to_string(),
            llm_url_required(LlmProvider::Ollama)
        );
        assert_eq!(
            llm_url_required(LlmProvider::Ollama),
            "ollama url is required when the ollama provider is enabled"
        );
        assert_eq!(
            llm_model_required(LlmProvider::OpenaiCompatible),
            "openai-compatible model is required when the openai-compatible provider is enabled"
        );
        assert!(LlmConfig::default().validate(false).is_ok());
        assert_eq!(
            LlmConfig {
                provider: Some(Provider::Unknown("future-provider".to_owned())),
                ..Default::default()
            }
            .validate(true)
            .unwrap_err()
            .to_string(),
            "unknown llm provider \"future-provider\""
        );
        let openai_compatible = |openai_compatible| LlmConfig {
            provider: Some(Provider::Known(LlmProvider::OpenaiCompatible)),
            ollama: OllamaConfig {
                url: Some("http://localhost:11434".to_owned()),
                generation: GenerationOptions {
                    batch_size: 0,
                    ..Default::default()
                },
                ..Default::default()
            },
            openai_compatible,
        };
        assert_eq!(
            openai_compatible(OpenaiCompatibleConfig::default())
                .validate(true)
                .unwrap_err()
                .to_string(),
            llm_url_required(LlmProvider::OpenaiCompatible)
        );
        assert!(
            openai_compatible(OpenaiCompatibleConfig::default())
                .validate(false)
                .is_ok()
        );
        assert_eq!(
            openai_compatible(OpenaiCompatibleConfig {
                url: Some("llama:8080/v1".to_owned()),
                ..Default::default()
            })
            .validate(true)
            .unwrap_err()
            .to_string(),
            invalid_base_url(LlmProvider::OpenaiCompatible, "llama:8080/v1")
        );
        assert_eq!(
            openai_compatible(OpenaiCompatibleConfig {
                url: Some("http://llama:8080/v1".to_owned()),
                model: "llama3".to_owned(),
                generation: GenerationOptions {
                    temperature: 3.0,
                    ..Default::default()
                },
                ..Default::default()
            })
            .validate(true)
            .unwrap_err()
            .to_string(),
            "temperature must be between 0.0 and 2.0"
        );
        assert_eq!(
            openai_compatible(OpenaiCompatibleConfig {
                url: Some("http://llama:8080/v1".to_owned()),
                model: " ".to_owned(),
                ..Default::default()
            })
            .validate(true)
            .unwrap_err()
            .to_string(),
            llm_model_required(LlmProvider::OpenaiCompatible)
        );
        let settings = openai_compatible(OpenaiCompatibleConfig {
            url: Some(" http://llama:8080/v1 ".to_owned()),
            model: " llama3 ".to_owned(),
            ..Default::default()
        })
        .settings()
        .unwrap();
        assert_eq!(
            (settings.url.as_str(), settings.model.as_str()),
            ("http://llama:8080/v1", "llama3")
        );
        let ollama = |generation| OllamaConfig {
            url: Some("http://localhost:11434".to_owned()),
            model: "llama3".to_owned(),
            think: false,
            generation,
        };
        assert!(
            LlmConfig {
                ollama: ollama(GenerationOptions::default()),
                ..Default::default()
            }
            .validate(true)
            .is_ok()
        );
        assert_eq!(
            LlmConfig {
                ollama: ollama(GenerationOptions {
                    batch_size: 0,
                    ..Default::default()
                }),
                ..Default::default()
            }
            .validate(true)
            .unwrap_err()
            .to_string(),
            BATCH_SIZE_RANGE
        );
        assert!(
            SecurityConfig {
                trusted_proxy_cidrs: vec!["10.0.0.0/8".to_owned()],
            }
            .validate(false)
            .is_ok()
        );
    }

    #[test]
    fn normalizes_mcp_hosts_and_rejects_unsafe_values() {
        assert_eq!(
            McpConfig {
                dynamic_redirect_hosts: vec![" EXAMPLE.COM ".to_owned(), String::new(), "api.example.com".to_owned()],
            }
            .normalize()
            .unwrap()
            .dynamic_redirect_hosts,
            ["example.com", "api.example.com"]
        );
        assert_eq!(
            McpConfig {
                dynamic_redirect_hosts: vec!["example.com:8443".to_owned()],
            }
            .normalize()
            .unwrap_err()
            .to_string(),
            "invalid dynamic redirect host \"example.com:8443\": use a bare hostname without scheme, path, or port"
        );
        assert!(validate_disable_all_auth_issuer("http://localhost:8080").is_ok());
        assert_eq!(
            validate_disable_all_auth_issuer("https://tallyo.test")
                .unwrap_err()
                .to_string(),
            super::DISABLE_ALL_AUTH_ISSUER
        );
    }
}
