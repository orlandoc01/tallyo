use std::sync::Arc;

use anyhow::Result;
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

use super::{all_scopes, seed};
use crate::{
    admin::{
        AuthConfig, EmailConfig, ExperimentalConfig, ExperimentalFeature, GoogleConfig, McpConfig,
        OpenaiCompatibleConfig, Patch, Provider, RuntimeTargets, SectionPatch, SecurityConfig, llm_model_required,
        llm_url_required, store as admin_store,
    },
    apierror::{ApiError, Code},
    auth::Scope,
    clients::llm::{BATCH_SIZE_RANGE, GenerationOptions, invalid_base_url},
    graph::configuration::{OBFUSCATED_SECRET, STORED_API_KEY_OTHER_SERVER, resolve_api_key},
    schema::{
        AuthorizationConfigurationInput, EmailCodeAuthnConfigurationInput, ExperimentalConfigurationInput,
        GeneralConfigurationInput, GoogleAuthnConfigurationInput, LlmCategorizationConfigurationInput,
        LlmCategorizationStatus, LlmProvider, McpConfigurationInput, OllamaProviderConfigurationInput,
        OpenaiCompatibleProviderConfigurationInput, SecurityConfigurationInput, UpdateConfigurationInput,
    },
    testutil::{openai_mock, wait_for},
    transactions::{LlmHealth, LlmHealthSnapshot, llm::LlmCategorizer, store::llm_store},
};

const LLM_STATUS_QUERY: &str = "{ llmCategorizationStatus { healthy lastError lastErrorAt lastSuccessAt } }";

fn update_input() -> UpdateConfigurationInput {
    UpdateConfigurationInput {
        locale: None,
        general: None,
        experimental: None,
        authorization: None,
        llm_categorization: None,
        google_authn: None,
        pass_key_authn: None,
        email_code_authn: None,
        mcp: None,
        security: None,
        setup_complete: None,
    }
}

fn stored<T>(enabled: bool, fields: T) -> Option<SectionPatch<T>> {
    Some(SectionPatch { enabled, fields })
}

#[tokio::test]
async fn configuration_obfuscates_secrets_and_reads_stored_sections() -> Result<()> {
    let fixture = seed().await?;
    admin_store::save_sections(
        &fixture.pool,
        &Patch {
            auth: stored(
                true,
                AuthConfig {
                    master_password: Some("master-secret-16ch".to_owned()),
                    ..AuthConfig::default()
                },
            ),
            google: stored(
                true,
                GoogleConfig {
                    google_client_id: None,
                    google_client_secret: Some("google-secret".to_owned()),
                },
            ),
            email: stored(
                true,
                EmailConfig {
                    smtp_password: Some("smtp-secret".to_owned()),
                    ..EmailConfig::default()
                },
            ),
            mcp: stored(
                true,
                McpConfig {
                    dynamic_redirect_hosts: vec!["claude.ai".to_owned()],
                },
            ),
            security: stored(
                true,
                SecurityConfig {
                    trusted_proxy_cidrs: vec!["10.0.0.0/24".to_owned()],
                },
            ),
            ..Patch::default()
        },
    )
    .await?;
    let resolver = fixture.resolver();
    resolver.admin.manager.load(true, false).await?;
    let schema = crate::graph::build_schema(resolver);
    let response = schema
        .execute(super::request(
            "{ configuration { dbPath port syncOff configFilePath locale { timezone } authorization { masterPassword disableAllAuth } googleAuthn { googleClientId googleClientSecret } emailCodeAuthn { smtpPassword smtpHost } mcp { enabled dynamicRedirectHosts } security { trustedProxyCidrs } llmCategorization { enabled provider allowedProviders ollama { url model batchSize think temperature maxOutputTokens requestTimeoutSeconds } openaiCompatible { url model apiKey batchSize temperature maxOutputTokens requestTimeoutSeconds } } passKeyAuthn { enabled webauthnRpOrigins } general { hideOwners } } generalConfiguration { disableWealthTracking } instanceTimezone }",
            all_scopes(),
        ))
        .await;
    assert!(response.errors.is_empty(), "{:?}", response.errors);
    let data = response.data.into_json()?;
    let configuration = &data["configuration"];
    assert_eq!(configuration["dbPath"], "/tmp/tallyo.db");
    assert_eq!(configuration["port"], "8080");
    assert_eq!(configuration["syncOff"], false);
    assert_eq!(configuration["configFilePath"], Value::Null);
    assert_eq!(configuration["locale"]["timezone"], "America/New_York");
    assert_eq!(configuration["authorization"]["masterPassword"], OBFUSCATED_SECRET);
    assert_eq!(configuration["authorization"]["disableAllAuth"], false);
    assert_eq!(configuration["googleAuthn"]["googleClientSecret"], OBFUSCATED_SECRET);
    assert_eq!(configuration["googleAuthn"]["googleClientId"], Value::Null);
    assert_eq!(configuration["emailCodeAuthn"]["smtpPassword"], OBFUSCATED_SECRET);
    assert_eq!(configuration["emailCodeAuthn"]["smtpHost"], Value::Null);
    assert_eq!(
        configuration["mcp"],
        json!({"enabled": true, "dynamicRedirectHosts": ["claude.ai"]})
    );
    assert_eq!(configuration["security"]["trustedProxyCidrs"], json!(["10.0.0.0/24"]));
    assert_eq!(
        configuration["llmCategorization"],
        json!({"enabled": false, "provider": "OLLAMA", "allowedProviders": ["OLLAMA"], "ollama": {"url": Value::Null, "model": "", "batchSize": 5, "think": false, "temperature": 0.1, "maxOutputTokens": 2048, "requestTimeoutSeconds": 300}, "openaiCompatible": {"url": Value::Null, "model": "", "apiKey": Value::Null, "batchSize": 5, "temperature": 0.1, "maxOutputTokens": 2048, "requestTimeoutSeconds": 300}})
    );
    assert_eq!(
        configuration["passKeyAuthn"],
        json!({"enabled": false, "webauthnRpOrigins": Value::Null})
    );
    assert_eq!(configuration["general"]["hideOwners"], false);
    assert_eq!(data["generalConfiguration"]["disableWealthTracking"], false);
    assert_eq!(data["instanceTimezone"], "America/New_York");

    let response = schema
        .execute(super::request("{ configuration { dbPath } }", vec![Scope::ReadOwners]))
        .await;
    assert_eq!(response.errors[0].message, "forbidden: read:settings access required");
    Ok(())
}

#[tokio::test]
async fn ollama_models_requires_write_settings_and_rejects_invalid_urls() -> Result<()> {
    let fixture = seed().await?;
    let schema = crate::graph::build_schema(fixture.resolver());
    let query = r#"{ ollamaModels(url: "ollama:11434") }"#;
    let response = schema.execute(super::request(query, vec![Scope::ReadSettings])).await;
    assert_eq!(response.errors[0].message, "forbidden: write:settings access required");

    let response = schema.execute(super::request(query, all_scopes())).await;
    assert_eq!(super::code(&response.errors[0]), "BAD_USER_INPUT");
    assert_eq!(
        response.errors[0].message,
        invalid_base_url(LlmProvider::Ollama, "ollama:11434")
    );
    Ok(())
}

#[tokio::test]
async fn llm_models_lists_either_provider_and_requires_write_settings() -> Result<()> {
    let fixture = seed().await?;
    let query = async |provider: &str, url: &str, scopes: Vec<Scope>| {
        fixture
            .execute(
                &format!(r#"{{ llmModels(provider: {provider}, url: "{url}") }}"#),
                scopes,
            )
            .await
    };
    let (_, errors) = query("OPENAI_COMPATIBLE", "llama:8080/v1", vec![Scope::ReadSettings]).await?;
    assert_eq!(errors[0].message, "forbidden: write:settings access required");

    for (provider, url, message) in [
        (
            "OLLAMA",
            "ollama:11434",
            invalid_base_url(LlmProvider::Ollama, "ollama:11434"),
        ),
        (
            "OPENAI_COMPATIBLE",
            "llama:8080/v1",
            invalid_base_url(LlmProvider::OpenaiCompatible, "llama:8080/v1"),
        ),
    ] {
        let (_, errors) = query(provider, url, all_scopes()).await?;
        assert_eq!(super::code(&errors[0]), "BAD_USER_INPUT");
        assert_eq!(errors[0].message, message);
    }

    let ollama = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/tags"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"models": [{"name": "llama3"}]})))
        .mount(&ollama)
        .await;
    let (data, errors) = query("OLLAMA", &ollama.uri(), all_scopes()).await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(data["llmModels"], json!(["llama3"]));

    let openai = MockServer::start().await;
    openai_mock::mount_models(&openai, &["qwen2.5:7b-instruct"]).await;
    let (data, errors) = query("OPENAI_COMPATIBLE", &openai_mock::base_url(&openai), all_scopes()).await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(data["llmModels"], json!(["qwen2.5:7b-instruct"]));
    assert_eq!(openai_mock::sent_authorization(&openai).await, [None]);
    Ok(())
}

#[tokio::test]
async fn llm_models_sends_the_stored_api_key_only_to_the_saved_server() -> Result<()> {
    let fixture = seed().await?;
    let resolver = fixture.resolver();
    resolver.admin.manager.load(true, false).await?;
    let server = MockServer::start().await;
    openai_mock::mount_models(&server, &["llama3"]).await;
    let other = MockServer::start().await;
    openai_mock::mount_models(&other, &["llama3"]).await;
    let models = async |url: &str, api_key: Option<&str>| {
        resolver
            .llm_models(LlmProvider::OpenaiCompatible, url, api_key.map(str::to_owned))
            .await
    };
    let refused = async |url: &str| -> Result<()> {
        let error = models(url, Some(OBFUSCATED_SECRET)).await.unwrap_err();
        let error = error.downcast_ref::<ApiError>().unwrap();
        assert_eq!(
            (error.code, error.message.as_str()),
            (Code::BadUserInput, STORED_API_KEY_OTHER_SERVER)
        );
        Ok(())
    };

    models(&openai_mock::base_url(&server), Some(OBFUSCATED_SECRET)).await?;
    assert_eq!(openai_mock::sent_authorization(&server).await, [None]);

    resolver
        .update_configuration(openai_compatible_update(
            false,
            Some(openai_compatible_input(&server.uri(), Some(openai_mock::API_KEY))),
        ))
        .await?;
    for api_key in [Some(OBFUSCATED_SECRET), Some("typed-api-key"), Some(""), None] {
        models(&openai_mock::base_url(&server), api_key).await?;
    }
    assert_eq!(
        openai_mock::sent_authorization(&server).await,
        [
            None,
            Some(format!("Bearer {}", openai_mock::API_KEY)),
            Some("Bearer typed-api-key".to_owned()),
            None,
            None
        ]
    );

    refused(&openai_mock::base_url(&other)).await?;
    assert_eq!(openai_mock::sent_authorization(&other).await, []);
    models(&openai_mock::base_url(&other), Some("typed-api-key")).await?;
    assert_eq!(
        openai_mock::sent_authorization(&other).await,
        [Some("Bearer typed-api-key".to_owned())]
    );
    Ok(())
}

fn openai_compatible_input(url: &str, api_key: Option<&str>) -> OpenaiCompatibleProviderConfigurationInput {
    OpenaiCompatibleProviderConfigurationInput {
        url: Some(url.to_owned()),
        model: "llama3".to_owned(),
        api_key: api_key.map(str::to_owned),
        batch_size: Some(50),
        temperature: Some(0.7),
        max_output_tokens: Some(4096),
        request_timeout_seconds: Some(900),
    }
}

fn openai_compatible_update(
    enabled: bool,
    openai_compatible: Option<OpenaiCompatibleProviderConfigurationInput>,
) -> UpdateConfigurationInput {
    UpdateConfigurationInput {
        llm_categorization: Some(LlmCategorizationConfigurationInput {
            enabled,
            provider: LlmProvider::OpenaiCompatible,
            ollama: OllamaProviderConfigurationInput {
                url: None,
                model: String::new(),
                batch_size: None,
                think: None,
                temperature: None,
                max_output_tokens: None,
                request_timeout_seconds: None,
            },
            openai_compatible,
        }),
        ..update_input()
    }
}

#[tokio::test]
async fn llm_categorization_status_requires_read_settings_and_is_healthy_when_disabled() -> Result<()> {
    let fixture = seed().await?;
    let (_, errors) = fixture.execute(LLM_STATUS_QUERY, vec![Scope::ReadOwners]).await?;
    assert_eq!(errors[0].message, "forbidden: read:settings access required");

    let (data, errors) = fixture.execute(LLM_STATUS_QUERY, all_scopes()).await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        data["llmCategorizationStatus"],
        json!({"healthy": true, "lastError": null, "lastErrorAt": null, "lastSuccessAt": null})
    );
    Ok(())
}

#[test]
fn llm_categorization_status_is_healthy_when_disabled_despite_a_recorded_error() {
    let health = LlmHealth {
        last_error: Some("ollama returned 502".to_owned()),
        last_error_at: Some(chrono::Utc::now()),
        last_success_at: None,
    };
    let disabled = LlmCategorizationStatus::from(LlmHealthSnapshot {
        enabled: false,
        health: health.clone(),
    });
    assert!(disabled.healthy);
    assert_eq!(disabled.last_error.as_deref(), Some("ollama returned 502"));
    let enabled = LlmCategorizationStatus::from(LlmHealthSnapshot { enabled: true, health });
    assert!(!enabled.healthy);
}

#[tokio::test]
async fn llm_categorization_status_reports_the_last_failure_while_enabled() -> Result<()> {
    let fixture = seed().await?;
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/generate"))
        .respond_with(ResponseTemplate::new(502))
        .mount(&server)
        .await;
    let resolver = fixture.resolver();
    let syncer = Arc::clone(&resolver.syncer);
    let cancel = CancellationToken::new();
    let worker = tokio::spawn({
        let syncer = Arc::clone(&syncer);
        let cancel = cancel.clone();
        async move { syncer.run_llm_worker(cancel).await }
    });
    llm_store::stage_uncategorized(&fixture.pool).await?;
    syncer
        .set_llm(Some(
            LlmCategorizer::new(&fixture.pool, server.uri(), "test", GenerationOptions::default()).await?,
        ))
        .await?;
    wait_for("the llm worker to record the failure", async || {
        Ok(syncer.llm_health().await.health.last_error.is_some())
    })
    .await?;
    cancel.cancel();
    worker.await?;

    let response = crate::graph::build_schema(resolver)
        .execute(super::request(LLM_STATUS_QUERY, all_scopes()))
        .await;
    assert!(response.errors.is_empty(), "{:?}", response.errors);
    let status = &response.data.into_json()?["llmCategorizationStatus"];
    assert_eq!(status["healthy"], false);
    assert_eq!(status["lastError"], "ollama returned 502");
    assert!(status["lastErrorAt"].is_string());
    assert_eq!(status["lastSuccessAt"], Value::Null);
    assert_eq!(llm_store::count_staged(&fixture.pool).await?, 0);
    Ok(())
}

#[tokio::test]
async fn configuration_without_stored_auth_falls_back_to_the_static_config() -> Result<()> {
    let fixture = seed().await?;
    let mut resolver = fixture.resolver();
    resolver.config = std::sync::Arc::new(crate::config::Config {
        config_file_path: Some("/etc/tallyo/config.yaml".into()),
        db_path: "/data/tallyo.db".into(),
        db_encryption_key: None,
        port: 9090,
        sync_off: true,
        authorization: crate::config::Authorization {
            disable_all_auth: true,
            master_password: Some(crate::config::MasterPassword::try_from(
                "env-secret-sixteen!".to_owned(),
            )?),
        },
    });
    let configuration = resolver.configuration();
    assert_eq!(
        configuration.config_file_path.as_deref(),
        Some("/etc/tallyo/config.yaml")
    );
    assert_eq!(configuration.port, "9090");
    assert!(configuration.sync_off);
    assert_eq!(
        configuration.authorization.master_password.as_deref(),
        Some(OBFUSCATED_SECRET)
    );
    assert!(configuration.authorization.disable_all_auth);
    assert_eq!(configuration.authorization.oauth_issuer_url, "");
    assert_eq!(configuration.security.trusted_proxy_cidrs, Vec::<String>::new());
    Ok(())
}

#[tokio::test]
async fn update_configuration_updates_dynamic_sections() -> Result<()> {
    let fixture = seed().await?;
    admin_store::save_sections(
        &fixture.pool,
        &Patch {
            google: stored(
                true,
                GoogleConfig {
                    google_client_id: Some("old".to_owned()),
                    google_client_secret: Some("secret".to_owned()),
                },
            ),
            ..Patch::default()
        },
    )
    .await?;
    let resolver = fixture.resolver();
    resolver.admin.manager.load(true, false).await?;

    let payload = resolver
        .update_configuration(UpdateConfigurationInput {
            general: Some(GeneralConfigurationInput {
                disable_transaction_tracking: true,
                disable_wealth_tracking: true,
                hide_owners: true,
            }),
            google_authn: Some(GoogleAuthnConfigurationInput {
                enabled: true,
                google_client_id: Some("new-client".to_owned()),
                google_client_secret: Some("new-secret".to_owned()),
            }),
            llm_categorization: Some(LlmCategorizationConfigurationInput {
                enabled: true,
                provider: LlmProvider::Ollama,
                ollama: OllamaProviderConfigurationInput {
                    url: Some("http://ollama:11434".to_owned()),
                    model: "llama3".to_owned(),
                    batch_size: Some(50),
                    think: Some(true),
                    temperature: None,
                    max_output_tokens: Some(4096),
                    request_timeout_seconds: None,
                },
                openai_compatible: None,
            }),
            mcp: Some(McpConfigurationInput {
                enabled: true,
                dynamic_redirect_hosts: Some(vec!["claude.ai".to_owned()]),
            }),
            security: Some(SecurityConfigurationInput {
                trusted_proxy_cidrs: vec![" 10.0.0.0/24 ".to_owned(), "127.0.0.1".to_owned(), " ".to_owned()],
            }),
            ..update_input()
        })
        .await?;
    let configuration = payload.configuration;
    assert_eq!(
        resolver
            .update_configuration(UpdateConfigurationInput {
                llm_categorization: Some(LlmCategorizationConfigurationInput {
                    enabled: true,
                    provider: LlmProvider::Ollama,
                    ollama: OllamaProviderConfigurationInput {
                        url: Some("http://ollama:11434".to_owned()),
                        model: "llama3".to_owned(),
                        batch_size: Some(-1),
                        think: None,
                        temperature: None,
                        max_output_tokens: None,
                        request_timeout_seconds: None,
                    },
                    openai_compatible: None,
                }),
                ..update_input()
            })
            .await
            .unwrap_err()
            .to_string(),
        BATCH_SIZE_RANGE
    );
    assert_eq!(
        configuration.google_authn.google_client_id.as_deref(),
        Some("new-client")
    );
    assert_eq!(
        configuration.google_authn.google_client_secret.as_deref(),
        Some(OBFUSCATED_SECRET)
    );
    assert!(
        configuration.general.disable_transaction_tracking
            && configuration.general.disable_wealth_tracking
            && configuration.general.hide_owners
    );
    assert!(configuration.llm_categorization.enabled);
    let ollama = &configuration.llm_categorization.ollama;
    assert_eq!(ollama.model, "llama3");
    assert_eq!(
        (
            ollama.batch_size,
            ollama.think,
            ollama.temperature,
            ollama.max_output_tokens,
            ollama.request_timeout_seconds
        ),
        (50, true, 0.1, 4096, 300)
    );
    assert!(configuration.mcp.enabled);
    assert_eq!(
        configuration.mcp.dynamic_redirect_hosts.as_deref(),
        Some(&["claude.ai".to_owned()][..])
    );
    assert_eq!(configuration.security.trusted_proxy_cidrs, ["10.0.0.0/24", "127.0.0.1"]);
    assert_eq!(
        admin_store::list_sections(&fixture.pool)
            .await?
            .google
            .fields
            .google_client_secret
            .as_deref(),
        Some("new-secret")
    );
    Ok(())
}

#[tokio::test]
async fn saving_the_openai_compatible_provider_runs_the_categorizer_against_it() -> Result<()> {
    let fixture = seed().await?;
    let server = MockServer::start().await;
    openai_mock::mount_chat_completion(&server, openai_mock::chat_completion(r#"{"ok":true}"#)).await;
    let resolver = fixture.resolver();
    let manager = &resolver.admin.manager;
    manager.load(true, false).await?;
    manager.set_runtime_targets(RuntimeTargets {
        syncer: Some(Arc::clone(&resolver.syncer)),
        ..Default::default()
    });
    let cancel = CancellationToken::new();
    let worker = tokio::spawn({
        let syncer = Arc::clone(&resolver.syncer);
        let cancel = cancel.clone();
        async move { syncer.run_llm_worker(cancel).await }
    });

    let llm = resolver
        .update_configuration(openai_compatible_update(
            true,
            Some(openai_compatible_input(
                &format!(" {}/ ", openai_mock::base_url(&server)),
                Some(openai_mock::API_KEY),
            )),
        ))
        .await?
        .configuration
        .llm_categorization;
    wait_for("the llm connection check to pass", async || {
        Ok(resolver.syncer.llm_health().await.health.last_success_at.is_some())
    })
    .await?;
    cancel.cancel();
    worker.await?;

    assert!(llm.enabled);
    assert_eq!(llm.provider, LlmProvider::OpenaiCompatible);
    assert_eq!(llm.allowed_providers, [LlmProvider::Ollama]);
    assert_eq!(llm.openai_compatible.api_key.as_deref(), Some(OBFUSCATED_SECRET));
    assert_eq!(llm.openai_compatible.batch_size, 50);
    let requests = server.received_requests().await.unwrap_or_default();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].url.path(), "/v1/chat/completions");
    assert_eq!(
        openai_mock::sent_authorization(&server).await,
        [Some(format!("Bearer {}", openai_mock::API_KEY))]
    );

    let error = resolver
        .update_configuration(openai_compatible_update(
            true,
            Some(openai_compatible_input("llama:8080/v1", None)),
        ))
        .await
        .unwrap_err();
    let error = error.downcast_ref::<ApiError>().unwrap();
    assert_eq!(
        (error.code, error.message.as_str()),
        (
            Code::BadUserInput,
            invalid_base_url(LlmProvider::OpenaiCompatible, "llama:8080/v1").as_str()
        )
    );
    Ok(())
}

#[tokio::test]
async fn saving_a_different_server_requires_retyping_the_api_key() -> Result<()> {
    let fixture = seed().await?;
    let server = MockServer::start().await;
    let other = MockServer::start().await;
    openai_mock::mount_chat_completion(&other, openai_mock::chat_completion(r#"{"ok":true}"#)).await;
    let resolver = fixture.resolver();
    let manager = &resolver.admin.manager;
    manager.load(true, false).await?;
    manager.set_runtime_targets(RuntimeTargets {
        syncer: Some(Arc::clone(&resolver.syncer)),
        ..Default::default()
    });
    let cancel = CancellationToken::new();
    let worker = tokio::spawn({
        let syncer = Arc::clone(&resolver.syncer);
        let cancel = cancel.clone();
        async move { syncer.run_llm_worker(cancel).await }
    });
    let save = async |enabled, url: Option<&str>, api_key| {
        resolver
            .update_configuration(openai_compatible_update(
                enabled,
                Some(OpenaiCompatibleProviderConfigurationInput {
                    url: url.map(str::to_owned),
                    ..openai_compatible_input("", api_key)
                }),
            ))
            .await
    };
    let stored_block = async || -> Result<_> {
        Ok(admin_store::list_sections(&fixture.pool)
            .await?
            .llm
            .fields
            .openai_compatible)
    };
    let other_url = openai_mock::base_url(&other);

    save(false, Some(&openai_mock::base_url(&server)), Some(openai_mock::API_KEY)).await?;
    for same_server in [Some(server.uri()), Some(format!(" {}/v2 ", server.uri())), None] {
        save(false, same_server.as_deref(), Some(OBFUSCATED_SECRET)).await?;
        let stored = stored_block().await?;
        assert_eq!(stored.url, same_server);
        assert_eq!(stored.api_key.as_deref(), Some(openai_mock::API_KEY));
    }
    save(false, Some(&server.uri()), Some(openai_mock::API_KEY)).await?;
    let saved = stored_block().await?;

    for enabled in [true, false] {
        let error = save(enabled, Some(&other_url), Some(OBFUSCATED_SECRET))
            .await
            .unwrap_err();
        let error = error.downcast_ref::<ApiError>().unwrap();
        assert_eq!(
            (error.code, error.message.as_str()),
            (Code::BadUserInput, STORED_API_KEY_OTHER_SERVER)
        );
        assert_eq!(stored_block().await?, saved);
    }
    resolver
        .update_configuration(openai_compatible_update(false, None))
        .await?;
    assert_eq!(stored_block().await?, saved);

    save(true, Some(&other_url), Some("typed-api-key")).await?;
    wait_for("the llm connection check to pass", async || {
        Ok(resolver.syncer.llm_health().await.health.last_success_at.is_some())
    })
    .await?;
    cancel.cancel();
    worker.await?;
    assert_eq!(
        openai_mock::sent_authorization(&other).await,
        [Some("Bearer typed-api-key".to_owned())]
    );
    assert_eq!(openai_mock::sent_authorization(&server).await, []);
    Ok(())
}

#[test]
fn the_stored_api_key_is_released_only_for_the_stored_origin() {
    let stored = |url: Option<&str>, api_key: Option<&str>| OpenaiCompatibleConfig {
        url: url.map(str::to_owned),
        api_key: api_key.map(str::to_owned),
        ..Default::default()
    };
    let key = Some(openai_mock::API_KEY);
    let https = Some("https://llama.test/v1");
    let cases = [
        (https, key, Some("https://llama.test/v2"), true),
        (https, key, Some("https://llama.test:443"), true),
        (https, key, Some(" https://LLAMA.test/ "), true),
        (Some("http://llama.test"), key, Some("http://llama.test:80/v1"), true),
        (https, key, Some("http://llama.test/v1"), false),
        (https, key, Some("https://llama.test:8443/v1"), false),
        (https, key, Some("https://other.test/v1"), false),
        (https, key, Some("llama.test/v1"), false),
        (Some("llama.test/v1"), key, Some("llama.test/v1"), false),
        (None, key, https, false),
        (https, key, None, true),
        (https, key, Some(" "), true),
        (None, None, https, true),
        (https, Some(""), Some("https://other.test/v1"), true),
    ];
    for (stored_url, stored_key, url, released) in cases {
        let stored = stored(stored_url, stored_key);
        let resolved = resolve_api_key(Some(OBFUSCATED_SECRET.to_owned()), url, &stored);
        match resolved {
            Ok(api_key) => {
                assert!(released, "{stored_url:?} -> {url:?}");
                assert_eq!(api_key, stored.api_key);
            }
            Err(error) => {
                assert!(!released, "{stored_url:?} -> {url:?}");
                assert_eq!(error.to_string(), STORED_API_KEY_OTHER_SERVER);
            }
        }
        for typed in [Some("typed-api-key".to_owned()), None] {
            assert_eq!(resolve_api_key(typed.clone(), url, &stored).unwrap(), typed);
        }
    }
}

#[tokio::test]
async fn openai_compatible_api_key_is_obfuscated_preserved_and_cleared() -> Result<()> {
    let fixture = seed().await?;
    let resolver = fixture.resolver();
    resolver.admin.manager.load(true, false).await?;
    let stored_block = async || -> Result<_> {
        Ok(admin_store::list_sections(&fixture.pool)
            .await?
            .llm
            .fields
            .openai_compatible)
    };
    let url = "http://llama:8080/v1";

    let llm = resolver
        .update_configuration(openai_compatible_update(
            false,
            Some(openai_compatible_input(url, Some(openai_mock::API_KEY))),
        ))
        .await?
        .configuration
        .llm_categorization;
    assert_eq!(llm.provider, LlmProvider::OpenaiCompatible);
    assert_eq!(
        (
            llm.openai_compatible.url.as_deref(),
            llm.openai_compatible.model.as_str(),
            llm.openai_compatible.api_key.as_deref(),
            llm.openai_compatible.batch_size,
            llm.openai_compatible.temperature,
            llm.openai_compatible.max_output_tokens,
            llm.openai_compatible.request_timeout_seconds
        ),
        (Some(url), "llama3", Some(OBFUSCATED_SECRET), 50, 0.7, 4096, 900)
    );
    let saved = stored_block().await?;
    assert_eq!(
        saved.generation,
        GenerationOptions {
            batch_size: 50,
            temperature: 0.7,
            max_output_tokens: 4096,
            request_timeout_seconds: 900,
        }
    );
    assert_eq!(saved.api_key.as_deref(), Some(openai_mock::API_KEY));
    assert_eq!(
        admin_store::list_sections(&fixture.pool).await?.llm.fields.provider,
        Some(Provider::Known(LlmProvider::OpenaiCompatible))
    );

    resolver
        .update_configuration(openai_compatible_update(
            false,
            Some(openai_compatible_input(url, Some(OBFUSCATED_SECRET))),
        ))
        .await?;
    assert_eq!(stored_block().await?, saved);

    resolver
        .update_configuration(openai_compatible_update(
            false,
            Some(openai_compatible_input(url, Some("typed-api-key"))),
        ))
        .await?;
    assert_eq!(stored_block().await?.api_key.as_deref(), Some("typed-api-key"));
    resolver
        .update_configuration(openai_compatible_update(
            false,
            Some(openai_compatible_input(url, Some(openai_mock::API_KEY))),
        ))
        .await?;

    let llm = resolver
        .update_configuration(openai_compatible_update(false, None))
        .await?
        .configuration
        .llm_categorization;
    assert_eq!(stored_block().await?, saved);
    assert_eq!(llm.openai_compatible.api_key.as_deref(), Some(OBFUSCATED_SECRET));

    let llm = resolver
        .update_configuration(openai_compatible_update(
            false,
            Some(openai_compatible_input(url, None)),
        ))
        .await?
        .configuration
        .llm_categorization;
    assert_eq!(stored_block().await?.api_key, None);
    assert_eq!(llm.openai_compatible.api_key, None);
    Ok(())
}

#[tokio::test]
async fn enabled_saves_validate_only_the_selected_provider_block() -> Result<()> {
    let fixture = seed().await?;
    let resolver = fixture.resolver();
    resolver.admin.manager.load(true, false).await?;
    let schema = crate::graph::build_schema(resolver);
    let untouched_openai = r#"{ url: null, model: "", apiKey: null, batchSize: 5, temperature: 0.1, maxOutputTokens: 2048, requestTimeoutSeconds: 300 }"#;
    let untouched_ollama = r#"{ url: null, model: "" }"#;
    let save = async |provider: &str, ollama: &str, openai_compatible: &str| {
        schema
            .execute(super::request(
                &format!(
                    "mutation {{ updateConfiguration(input: {{ llmCategorization: {{ enabled: true, provider: {provider}, ollama: {ollama}, openaiCompatible: {openai_compatible} }} }}) {{ configuration {{ llmCategorization {{ enabled provider }} }} }} }}"
                ),
                all_scopes(),
            ))
            .await
    };

    for (provider, ollama, openai_compatible) in [
        (
            "OLLAMA",
            r#"{ url: "http://ollama:11434", model: "llama3" }"#,
            untouched_openai,
        ),
        (
            "OPENAI_COMPATIBLE",
            untouched_ollama,
            r#"{ url: "http://llama:8080/v1", model: "llama3", apiKey: null }"#,
        ),
    ] {
        let response = save(provider, ollama, openai_compatible).await;
        assert!(response.errors.is_empty(), "{:?}", response.errors);
        assert_eq!(
            response.data.into_json()?["updateConfiguration"]["configuration"]["llmCategorization"],
            json!({"enabled": true, "provider": provider})
        );
    }

    for (provider, ollama, openai_compatible, message) in [
        (
            "OLLAMA",
            untouched_ollama,
            r#"{ url: "http://llama:8080/v1", model: "llama3" }"#,
            llm_url_required(LlmProvider::Ollama),
        ),
        (
            "OLLAMA",
            r#"{ url: "http://ollama:11434", model: "" }"#,
            untouched_openai,
            llm_model_required(LlmProvider::Ollama),
        ),
        (
            "OPENAI_COMPATIBLE",
            r#"{ url: "http://ollama:11434", model: "llama3" }"#,
            untouched_openai,
            llm_url_required(LlmProvider::OpenaiCompatible),
        ),
        (
            "OPENAI_COMPATIBLE",
            untouched_ollama,
            r#"{ url: "http://llama:8080/v1", model: "" }"#,
            llm_model_required(LlmProvider::OpenaiCompatible),
        ),
    ] {
        let response = save(provider, ollama, openai_compatible).await;
        assert_eq!(super::code(&response.errors[0]), "BAD_USER_INPUT", "{message}");
        assert_eq!(response.errors[0].message, message);
    }
    Ok(())
}

#[tokio::test]
async fn allowed_providers_lists_openai_compatible_only_while_the_flag_is_on() -> Result<()> {
    let fixture = seed().await?;
    let resolver = fixture.resolver();
    resolver.admin.manager.load(true, false).await?;
    let allowed_providers = async |openai_compatible| -> Result<_> {
        Ok(resolver
            .update_configuration(UpdateConfigurationInput {
                experimental: Some(ExperimentalConfigurationInput {
                    taxes: false,
                    credit_cards_extended: false,
                    coinbase: false,
                    openai_compatible,
                }),
                ..update_input()
            })
            .await?
            .configuration
            .llm_categorization
            .allowed_providers)
    };

    assert_eq!(
        resolver.configuration().llm_categorization.allowed_providers,
        [LlmProvider::Ollama]
    );
    assert_eq!(
        allowed_providers(true).await?,
        [LlmProvider::Ollama, LlmProvider::OpenaiCompatible]
    );
    assert_eq!(allowed_providers(false).await?, [LlmProvider::Ollama]);

    let llm = resolver
        .update_configuration(openai_compatible_update(
            false,
            Some(openai_compatible_input("http://llama:8080/v1", None)),
        ))
        .await?
        .configuration
        .llm_categorization;
    assert_eq!(llm.provider, LlmProvider::OpenaiCompatible);
    assert_eq!(llm.allowed_providers, [LlmProvider::Ollama]);
    Ok(())
}

#[tokio::test]
async fn update_configuration_preserves_placeholders_and_omitted_hosts() -> Result<()> {
    let fixture = seed().await?;
    admin_store::save_sections(
        &fixture.pool,
        &Patch {
            auth: stored(
                true,
                AuthConfig {
                    master_password: Some("master-secret-16ch".to_owned()),
                    ..AuthConfig::default()
                },
            ),
            google: stored(
                true,
                GoogleConfig {
                    google_client_id: Some("id".to_owned()),
                    google_client_secret: Some("google-secret".to_owned()),
                },
            ),
            email: stored(
                true,
                EmailConfig {
                    smtp_password: Some("smtp-secret".to_owned()),
                    ..EmailConfig::default()
                },
            ),
            mcp: stored(
                true,
                McpConfig {
                    dynamic_redirect_hosts: vec!["claude.ai".to_owned()],
                },
            ),
            ..Patch::default()
        },
    )
    .await?;
    let resolver = fixture.resolver();
    resolver.admin.manager.load(true, false).await?;

    resolver
        .update_configuration(UpdateConfigurationInput {
            authorization: Some(AuthorizationConfigurationInput {
                master_password: Some(OBFUSCATED_SECRET.to_owned()),
                disable_all_auth: false,
                oauth_issuer_url: "https://issuer.example.com".to_owned(),
                frontend_redirect_uris: vec!["https://app.example.com/callback".to_owned()],
                access_token_lifetime: "15m".to_owned(),
                refresh_token_lifetime: "168h".to_owned(),
                dev_cors_allowed_origins: Some(vec!["http://localhost:5173".to_owned()]),
            }),
            google_authn: Some(GoogleAuthnConfigurationInput {
                enabled: true,
                google_client_id: Some("id".to_owned()),
                google_client_secret: Some(OBFUSCATED_SECRET.to_owned()),
            }),
            email_code_authn: Some(EmailCodeAuthnConfigurationInput {
                enabled: false,
                smtp_host: None,
                smtp_port: "587".to_owned(),
                smtp_from: None,
                smtp_username: None,
                smtp_password: Some(OBFUSCATED_SECRET.to_owned()),
            }),
            mcp: Some(McpConfigurationInput {
                enabled: true,
                dynamic_redirect_hosts: None,
            }),
            ..update_input()
        })
        .await?;
    let sections = admin_store::list_sections(&fixture.pool).await?;
    assert_eq!(
        sections.auth.fields.master_password.as_deref(),
        Some("master-secret-16ch")
    );
    assert_eq!(sections.auth.fields.oauth_issuer_url, "https://issuer.example.com");
    assert_eq!(sections.auth.fields.dev_cors_allowed_origins, ["http://localhost:5173"]);
    assert_eq!(
        sections.google.fields.google_client_secret.as_deref(),
        Some("google-secret")
    );
    assert_eq!(sections.email.fields.smtp_password.as_deref(), Some("smtp-secret"));
    assert_eq!(sections.mcp.fields.dynamic_redirect_hosts, ["claude.ai"]);

    let configuration = resolver.configuration();
    assert_eq!(
        configuration.authorization.oauth_issuer_url,
        "https://issuer.example.com"
    );
    assert_eq!(
        configuration.authorization.frontend_redirect_uris,
        ["https://app.example.com/callback"]
    );
    assert_eq!(
        configuration.authorization.dev_cors_allowed_origins.as_deref(),
        Some(&["http://localhost:5173".to_owned()][..])
    );
    assert_eq!(
        configuration.mcp.dynamic_redirect_hosts.as_deref(),
        Some(&["claude.ai".to_owned()][..])
    );
    Ok(())
}

#[tokio::test]
async fn update_configuration_marks_setup_complete_through_graphql() -> Result<()> {
    let fixture = seed().await?;
    let resolver = fixture.resolver();
    resolver.admin.manager.load(true, false).await?;
    let manager = resolver.admin.manager.clone();
    let schema = crate::graph::build_schema(resolver);
    let response = schema
        .execute(super::request(
            r#"mutation { updateConfiguration(input: {
                authorization: { disableAllAuth: false, oauthIssuerUrl: "https://spend.example", frontendRedirectUris: ["https://spend.example/auth/callback"], accessTokenLifetime: "15m", refreshTokenLifetime: "168h" },
                googleAuthn: { enabled: true, googleClientId: "id", googleClientSecret: "secret" },
                locale: { timezone: "Europe/Paris" },
                setupComplete: true
            }) { configuration { locale { timezone } googleAuthn { enabled googleClientSecret } authorization { accessTokenLifetime } } } }"#,
            all_scopes(),
        ))
        .await;
    assert!(response.errors.is_empty(), "{:?}", response.errors);
    let data = response.data.into_json()?;
    assert_eq!(
        data["updateConfiguration"]["configuration"],
        json!({"locale": {"timezone": "Europe/Paris"}, "googleAuthn": {"enabled": true, "googleClientSecret": OBFUSCATED_SECRET}, "authorization": {"accessTokenLifetime": "15m"}})
    );
    let sections = manager.sections();
    assert!(sections.setup_complete.enabled && sections.setup_complete.stored);
    assert_eq!(manager.timezone(), "Europe/Paris");

    let response = schema
        .execute(super::request(
            r#"mutation { updateConfiguration(input: { locale: { timezone: "Mars/Olympus" } }) { configuration { locale { timezone } } } }"#,
            all_scopes(),
        ))
        .await;
    assert_eq!(super::code(&response.errors[0]), "BAD_USER_INPUT");
    Ok(())
}

#[tokio::test]
async fn experimental_flags_persist_and_are_readable_by_any_signed_in_user() -> Result<()> {
    let fixture = seed().await?;
    let resolver = fixture.resolver();
    resolver.admin.manager.load(true, false).await?;
    let schema = crate::graph::build_schema(resolver);
    let update = async |input: &str| -> Result<Value> {
        let response = schema
            .execute(super::request(
                &format!(
                    "mutation {{ updateConfiguration(input: {input}) {{ configuration {{ experimental {{ taxes creditCardsExtended coinbase openaiCompatible }} }} }} }}"
                ),
                all_scopes(),
            ))
            .await;
        assert!(response.errors.is_empty(), "{:?}", response.errors);
        Ok(response.data.into_json()?["updateConfiguration"]["configuration"]["experimental"].take())
    };
    let read = async || -> Result<Value> {
        let response = schema
            .execute(super::request(
                "{ experimentalConfiguration { taxes creditCardsExtended coinbase openaiCompatible } }",
                vec![Scope::ReadOwners],
            ))
            .await;
        assert!(response.errors.is_empty(), "{:?}", response.errors);
        Ok(response.data.into_json()?["experimentalConfiguration"].take())
    };

    assert_eq!(
        read().await?,
        json!({"taxes": false, "creditCardsExtended": false, "coinbase": false, "openaiCompatible": false})
    );

    let taxes_only = json!({"taxes": true, "creditCardsExtended": false, "coinbase": false, "openaiCompatible": false});
    assert_eq!(
        update(
            "{ experimental: { taxes: true, creditCardsExtended: false, coinbase: false, openaiCompatible: false } }"
        )
        .await?,
        taxes_only
    );
    assert_eq!(read().await?, taxes_only);
    assert_eq!(
        admin_store::list_sections(&fixture.pool).await?.experimental.fields,
        ExperimentalConfig {
            taxes: true,
            ..Default::default()
        }
    );

    assert_eq!(
        update("{ general: { disableTransactionTracking: false, disableWealthTracking: false, hideOwners: true } }")
            .await?,
        taxes_only
    );
    assert_eq!(read().await?, taxes_only);

    let cards_only = json!({"taxes": false, "creditCardsExtended": true, "coinbase": false, "openaiCompatible": false});
    assert_eq!(
        update(
            "{ experimental: { taxes: false, creditCardsExtended: true, coinbase: false, openaiCompatible: false } }"
        )
        .await?,
        cards_only
    );
    assert_eq!(read().await?, cards_only);

    let coinbase_only =
        json!({"taxes": false, "creditCardsExtended": false, "coinbase": true, "openaiCompatible": false});
    assert_eq!(
        update(
            "{ experimental: { taxes: false, creditCardsExtended: false, coinbase: true, openaiCompatible: false } }"
        )
        .await?,
        coinbase_only
    );
    assert_eq!(read().await?, coinbase_only);
    assert!(
        admin_store::list_sections(&fixture.pool)
            .await?
            .experimental
            .fields
            .allows(ExperimentalFeature::Coinbase)
    );

    let openai_only =
        json!({"taxes": false, "creditCardsExtended": false, "coinbase": false, "openaiCompatible": true});
    assert_eq!(
        update(
            "{ experimental: { taxes: false, creditCardsExtended: false, coinbase: false, openaiCompatible: true } }"
        )
        .await?,
        openai_only
    );
    assert_eq!(read().await?, openai_only);
    assert!(
        admin_store::list_sections(&fixture.pool)
            .await?
            .experimental
            .fields
            .allows(ExperimentalFeature::OpenaiCompatible)
    );
    Ok(())
}
