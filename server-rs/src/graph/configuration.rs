use anyhow::{Result, ensure};
use url::Url;

use super::Resolver;
use crate::{
    admin::{
        AuthConfig, EmailConfig, ExperimentalConfig, ExperimentalFeature, GeneralConfig, GoogleConfig, LlmConfig,
        LocaleConfig, McpConfig, OllamaConfig, OpenaiCompatibleConfig, Patch, Provider, Section, SectionPatch,
        SecurityConfig, SetupCompleteConfig, WebAuthnConfig,
    },
    apierror::ApiError,
    clients::{
        llm::{GenerationOptions, validate_base_url},
        ollama, openai,
    },
    config::Config,
    schema::{
        AuthorizationConfiguration, Configuration, EmailCodeAuthnConfiguration, ExperimentalConfiguration,
        GeneralConfiguration, GoogleAuthnConfiguration, LlmCategorizationConfiguration,
        LlmCategorizationConfigurationInput, LlmCategorizationStatus, LlmProvider, Locale, McpConfiguration,
        OllamaProviderConfiguration, OpenaiCompatibleProviderConfiguration, OpenaiCompatibleProviderConfigurationInput,
        PassKeyAuthnConfiguration, SecurityConfiguration, UpdateConfigurationInput, UpdateConfigurationPayload,
    },
    transactions::LlmHealthSnapshot,
    utils::timezone::FALLBACK_TIMEZONE,
};

pub(crate) const OBFUSCATED_SECRET: &str = "********";
pub(super) const STORED_API_KEY_OTHER_SERVER: &str =
    "The saved API key is only sent to the saved server. Re-enter the API key to use a different server.";

impl From<LlmHealthSnapshot> for LlmCategorizationStatus {
    fn from(LlmHealthSnapshot { enabled, health }: LlmHealthSnapshot) -> Self {
        Self {
            healthy: !(enabled && health.last_error.is_some()),
            last_error: health.last_error,
            last_error_at: health.last_error_at,
            last_success_at: health.last_success_at,
        }
    }
}

impl Resolver {
    pub fn configuration(&self) -> Configuration {
        let config = &self.config;
        let sections = self.admin.manager.sections();
        Configuration {
            config_file_path: config
                .config_file_path
                .as_ref()
                .map(|path| path.display().to_string())
                .filter(|path| !path.is_empty()),
            db_path: config.db_path.display().to_string(),
            port: config.port.to_string(),
            sync_off: config.sync_off,
            locale: locale_configuration(&sections.locale),
            general: general_configuration(&sections.general),
            experimental: experimental_configuration(&sections.experimental),
            authorization: authorization_configuration(&sections.auth, config),
            llm_categorization: llm_categorization_configuration(&sections.llm, &sections.experimental.fields),
            google_authn: google_configuration(&sections.google),
            pass_key_authn: webauthn_configuration(&sections.webauthn),
            email_code_authn: email_configuration(&sections.email),
            mcp: mcp_configuration(&sections.mcp),
            security: security_configuration(&sections.security),
        }
    }

    pub fn general_configuration(&self) -> GeneralConfiguration {
        general_configuration(&self.admin.manager.sections().general)
    }

    pub fn experimental_configuration(&self) -> ExperimentalConfiguration {
        experimental_configuration(&self.admin.manager.sections().experimental)
    }

    pub fn instance_timezone(&self) -> String {
        self.admin.manager.timezone()
    }

    pub async fn ollama_models(&self, url: &str) -> Result<Vec<String>> {
        ollama::list_models(url)
            .await
            .map_err(|error| ApiError::bad_input(format!("{error:#}")).into())
    }

    pub async fn llm_models(&self, provider: LlmProvider, url: &str, api_key: Option<String>) -> Result<Vec<String>> {
        match provider {
            LlmProvider::Ollama => self.ollama_models(url).await,
            LlmProvider::OpenaiCompatible => {
                validate_base_url(provider, url.trim()).map_err(|error| ApiError::bad_input(error.to_string()))?;
                let api_key = resolve_api_key(
                    api_key,
                    Some(url),
                    &self.admin.manager.sections().llm.fields.openai_compatible,
                )?;
                openai::list_models(url, api_key.as_deref().filter(|api_key| !api_key.is_empty()))
                    .await
                    .map_err(|error| ApiError::bad_input(format!("{error:#}")).into())
            }
        }
    }

    pub async fn llm_categorization_status(&self) -> LlmCategorizationStatus {
        self.syncer.llm_health().await.into()
    }

    pub async fn update_configuration(&self, input: UpdateConfigurationInput) -> Result<UpdateConfigurationPayload> {
        let current = self.admin.manager.sections();
        let llm = input
            .llm_categorization
            .map(|llm| llm_patch(llm, &current.llm.fields.openai_compatible))
            .transpose()?;
        let patch = Patch {
            locale: input.locale.map(|locale| SectionPatch {
                enabled: false,
                fields: LocaleConfig {
                    timezone: locale.timezone,
                },
            }),
            general: input.general.map(|general| SectionPatch {
                enabled: true,
                fields: GeneralConfig {
                    disable_transaction_tracking: general.disable_transaction_tracking,
                    disable_wealth_tracking: general.disable_wealth_tracking,
                    hide_owners: general.hide_owners,
                },
            }),
            experimental: input.experimental.map(|experimental| SectionPatch {
                enabled: true,
                fields: ExperimentalConfig {
                    taxes: experimental.taxes,
                    credit_cards_extended: experimental.credit_cards_extended,
                    coinbase: experimental.coinbase,
                    openai_compatible: experimental.openai_compatible,
                },
            }),
            setup_complete: input.setup_complete.filter(|complete| *complete).map(|_| SectionPatch {
                enabled: true,
                fields: SetupCompleteConfig {},
            }),
            auth: input.authorization.map(|auth| SectionPatch {
                enabled: !auth.disable_all_auth,
                fields: AuthConfig {
                    access_token_lifetime: auth.access_token_lifetime,
                    dev_cors_allowed_origins: auth.dev_cors_allowed_origins.unwrap_or_default(),
                    frontend_redirect_uris: auth.frontend_redirect_uris,
                    master_password: preserve_secret(auth.master_password, &current.auth.fields.master_password),
                    oauth_issuer_url: auth.oauth_issuer_url,
                    refresh_token_lifetime: auth.refresh_token_lifetime,
                },
            }),
            llm,
            google: input.google_authn.map(|google| SectionPatch {
                enabled: google.enabled,
                fields: GoogleConfig {
                    google_client_id: google.google_client_id,
                    google_client_secret: preserve_secret(
                        google.google_client_secret,
                        &current.google.fields.google_client_secret,
                    ),
                },
            }),
            webauthn: input.pass_key_authn.map(|passkey| SectionPatch {
                enabled: passkey.enabled,
                fields: WebAuthnConfig {
                    webauthn_rp_id: passkey.webauthn_rp_id,
                    webauthn_rp_name: passkey.webauthn_rp_name,
                    webauthn_rp_origins: passkey.webauthn_rp_origins.unwrap_or_default(),
                },
            }),
            email: input.email_code_authn.map(|email| SectionPatch {
                enabled: email.enabled,
                fields: EmailConfig {
                    smtp_from: email.smtp_from,
                    smtp_host: email.smtp_host,
                    smtp_password: preserve_secret(email.smtp_password, &current.email.fields.smtp_password),
                    smtp_port: email.smtp_port,
                    smtp_username: email.smtp_username,
                },
            }),
            mcp: input.mcp.map(|mcp| SectionPatch {
                enabled: mcp.enabled,
                fields: McpConfig {
                    dynamic_redirect_hosts: mcp
                        .dynamic_redirect_hosts
                        .unwrap_or_else(|| current.mcp.fields.dynamic_redirect_hosts.clone()),
                },
            }),
            security: input.security.map(|security| SectionPatch {
                enabled: true,
                fields: SecurityConfig {
                    trusted_proxy_cidrs: clean_string_list(&security.trusted_proxy_cidrs),
                },
            }),
        };
        self.admin.manager.update_sections(patch).await?;
        Ok(UpdateConfigurationPayload {
            configuration: self.configuration(),
        })
    }
}

fn authorization_configuration(section: &Section<AuthConfig>, fallback: &Config) -> AuthorizationConfiguration {
    if !section.stored {
        return AuthorizationConfiguration {
            master_password: secret_value(fallback.authorization.master_password.as_ref().map(|p| p.as_str())),
            disable_all_auth: fallback.authorization.disable_all_auth,
            oauth_issuer_url: String::new(),
            frontend_redirect_uris: Vec::new(),
            access_token_lifetime: String::new(),
            refresh_token_lifetime: String::new(),
            dev_cors_allowed_origins: None,
        };
    }
    let fields = &section.fields;
    AuthorizationConfiguration {
        master_password: secret_value(fields.master_password.as_deref()),
        disable_all_auth: !section.enabled,
        oauth_issuer_url: fields.oauth_issuer_url.clone(),
        frontend_redirect_uris: fields.frontend_redirect_uris.clone(),
        access_token_lifetime: fields.access_token_lifetime.clone(),
        refresh_token_lifetime: fields.refresh_token_lifetime.clone(),
        dev_cors_allowed_origins: string_list_value(&fields.dev_cors_allowed_origins),
    }
}

fn general_configuration(section: &Section<GeneralConfig>) -> GeneralConfiguration {
    GeneralConfiguration {
        disable_transaction_tracking: section.fields.disable_transaction_tracking,
        disable_wealth_tracking: section.fields.disable_wealth_tracking,
        hide_owners: section.fields.hide_owners,
    }
}

fn experimental_configuration(section: &Section<ExperimentalConfig>) -> ExperimentalConfiguration {
    ExperimentalConfiguration {
        taxes: section.fields.taxes,
        credit_cards_extended: section.fields.credit_cards_extended,
        coinbase: section.fields.coinbase,
        openai_compatible: section.fields.openai_compatible,
    }
}

fn llm_categorization_configuration(
    section: &Section<LlmConfig>,
    experimental: &ExperimentalConfig,
) -> LlmCategorizationConfiguration {
    let generation = &section.fields.ollama.generation;
    let openai_compatible = &section.fields.openai_compatible;
    LlmCategorizationConfiguration {
        enabled: section.enabled,
        provider: match section.fields.provider {
            Some(Provider::Known(provider)) => provider,
            Some(Provider::Unknown(_)) | None => LlmProvider::Ollama,
        },
        allowed_providers: [LlmProvider::Ollama]
            .into_iter()
            .chain(
                experimental
                    .allows(ExperimentalFeature::OpenaiCompatible)
                    .then_some(LlmProvider::OpenaiCompatible),
            )
            .collect(),
        ollama: OllamaProviderConfiguration {
            url: nonempty(section.fields.ollama.url.as_deref()),
            model: section.fields.ollama.model.clone(),
            batch_size: graphql_int(generation.batch_size),
            think: section.fields.ollama.think,
            temperature: generation.temperature,
            max_output_tokens: graphql_int(generation.max_output_tokens),
            request_timeout_seconds: graphql_int(generation.request_timeout_seconds),
        },
        openai_compatible: OpenaiCompatibleProviderConfiguration {
            url: nonempty(openai_compatible.url.as_deref()),
            model: openai_compatible.model.clone(),
            api_key: secret_value(openai_compatible.api_key.as_deref()),
            batch_size: graphql_int(openai_compatible.generation.batch_size),
            temperature: openai_compatible.generation.temperature,
            max_output_tokens: graphql_int(openai_compatible.generation.max_output_tokens),
            request_timeout_seconds: graphql_int(openai_compatible.generation.request_timeout_seconds),
        },
    }
}

fn llm_patch(
    llm: LlmCategorizationConfigurationInput,
    stored: &OpenaiCompatibleConfig,
) -> Result<SectionPatch<LlmConfig>> {
    Ok(SectionPatch {
        enabled: llm.enabled,
        fields: LlmConfig {
            provider: Some(Provider::Known(llm.provider)),
            ollama: OllamaConfig {
                url: llm.ollama.url,
                model: llm.ollama.model,
                think: llm.ollama.think.unwrap_or_default(),
                generation: GenerationInput {
                    batch_size: llm.ollama.batch_size,
                    temperature: llm.ollama.temperature,
                    max_output_tokens: llm.ollama.max_output_tokens,
                    request_timeout_seconds: llm.ollama.request_timeout_seconds,
                }
                .into(),
            },
            openai_compatible: llm
                .openai_compatible
                .map(|input| openai_compatible_config(input, stored))
                .transpose()?
                .unwrap_or_else(|| stored.clone()),
        },
    })
}

fn openai_compatible_config(
    input: OpenaiCompatibleProviderConfigurationInput,
    stored: &OpenaiCompatibleConfig,
) -> Result<OpenaiCompatibleConfig> {
    Ok(OpenaiCompatibleConfig {
        api_key: resolve_api_key(input.api_key, input.url.as_deref(), stored)?,
        url: input.url,
        model: input.model,
        generation: GenerationInput {
            batch_size: input.batch_size,
            temperature: input.temperature,
            max_output_tokens: input.max_output_tokens,
            request_timeout_seconds: input.request_timeout_seconds,
        }
        .into(),
    })
}

pub(super) fn resolve_api_key(
    api_key: Option<String>,
    url: Option<&str>,
    stored: &OpenaiCompatibleConfig,
) -> Result<Option<String>> {
    match api_key {
        Some(api_key) if api_key == OBFUSCATED_SECRET => {
            let key_is_stored = stored.api_key.as_deref().is_some_and(|api_key| !api_key.is_empty());
            let url = url.map(str::trim).filter(|url| !url.is_empty());
            ensure!(
                !key_is_stored || url.is_none_or(|url| same_origin(url, stored.url.as_deref())),
                ApiError::bad_input(STORED_API_KEY_OTHER_SERVER)
            );
            Ok(stored.api_key.clone())
        }
        api_key => Ok(api_key),
    }
}

fn same_origin(url: &str, stored_url: Option<&str>) -> bool {
    let origin = |url: &str| Url::parse(url.trim()).ok().map(|url| url.origin());
    let stored_origin = stored_url.and_then(origin);
    stored_origin.is_some() && stored_origin == origin(url)
}

struct GenerationInput {
    batch_size: Option<i32>,
    temperature: Option<f64>,
    max_output_tokens: Option<i32>,
    request_timeout_seconds: Option<i32>,
}

impl From<GenerationInput> for GenerationOptions {
    fn from(input: GenerationInput) -> Self {
        let defaults = Self::default();
        Self {
            batch_size: input.batch_size.map_or(defaults.batch_size, unsigned),
            temperature: input.temperature.unwrap_or(defaults.temperature),
            max_output_tokens: input.max_output_tokens.map_or(defaults.max_output_tokens, unsigned),
            request_timeout_seconds: input
                .request_timeout_seconds
                .map_or(defaults.request_timeout_seconds, unsigned),
        }
    }
}

// Negative inputs collapse to zero so the range validation reports them.
fn unsigned<T: TryFrom<i32> + Default>(value: i32) -> T {
    T::try_from(value).unwrap_or_default()
}

fn graphql_int(value: impl TryInto<i32>) -> i32 {
    value.try_into().unwrap_or(i32::MAX)
}

fn google_configuration(section: &Section<GoogleConfig>) -> GoogleAuthnConfiguration {
    GoogleAuthnConfiguration {
        enabled: section.enabled,
        google_client_id: nonempty(section.fields.google_client_id.as_deref()),
        google_client_secret: secret_value(section.fields.google_client_secret.as_deref()),
    }
}

fn webauthn_configuration(section: &Section<WebAuthnConfig>) -> PassKeyAuthnConfiguration {
    PassKeyAuthnConfiguration {
        enabled: section.enabled,
        webauthn_rp_id: nonempty(section.fields.webauthn_rp_id.as_deref()),
        webauthn_rp_name: section.fields.webauthn_rp_name.clone(),
        webauthn_rp_origins: string_list_value(&section.fields.webauthn_rp_origins),
    }
}

fn email_configuration(section: &Section<EmailConfig>) -> EmailCodeAuthnConfiguration {
    EmailCodeAuthnConfiguration {
        enabled: section.enabled,
        smtp_host: nonempty(section.fields.smtp_host.as_deref()),
        smtp_port: section.fields.smtp_port.clone(),
        smtp_from: nonempty(section.fields.smtp_from.as_deref()),
        smtp_username: nonempty(section.fields.smtp_username.as_deref()),
        smtp_password: secret_value(section.fields.smtp_password.as_deref()),
    }
}

fn mcp_configuration(section: &Section<McpConfig>) -> McpConfiguration {
    McpConfiguration {
        enabled: section.enabled,
        dynamic_redirect_hosts: string_list_value(&section.fields.dynamic_redirect_hosts),
    }
}

fn security_configuration(section: &Section<SecurityConfig>) -> SecurityConfiguration {
    SecurityConfiguration {
        trusted_proxy_cidrs: clean_string_list(&section.fields.trusted_proxy_cidrs),
    }
}

fn locale_configuration(section: &Section<LocaleConfig>) -> Locale {
    Locale {
        timezone: Some(section.fields.timezone.as_str())
            .filter(|timezone| section.stored && !timezone.is_empty())
            .unwrap_or(FALLBACK_TIMEZONE)
            .to_owned(),
    }
}

fn secret_value(value: Option<&str>) -> Option<String> {
    nonempty(value).map(|_| OBFUSCATED_SECRET.to_owned())
}

fn nonempty(value: Option<&str>) -> Option<String> {
    value.filter(|value| !value.is_empty()).map(ToOwned::to_owned)
}

fn string_list_value(values: &[String]) -> Option<Vec<String>> {
    (!values.is_empty()).then(|| values.to_vec())
}

fn clean_string_list(values: &[String]) -> Vec<String> {
    values
        .iter()
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

fn preserve_secret(value: Option<String>, current: &Option<String>) -> Option<String> {
    match value {
        Some(value) if value == OBFUSCATED_SECRET => current.clone(),
        value => value,
    }
}
