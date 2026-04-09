use crate::{
    common::{
        ai_services_config, database_config, redis_config, runtime_config, shopify_config,
        supabase_config, AiClientPolicyConfig, AiServicesConfig, DatabaseConfig, RedisConfig,
        RuntimeConfig, ShopifyConfig, SupabaseConfig,
    },
    env::{bool_or_default, parse_or_default, ConfigError},
};

#[derive(Clone, Debug)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
}

#[derive(Clone, Debug)]
pub struct CorsConfig {
    pub allowed_origins: Vec<String>,
    pub allow_credentials: bool,
    pub allowed_methods: Vec<String>,
    pub allowed_headers: Vec<String>,
    pub exposed_headers: Vec<String>,
    pub max_age_seconds: u64,
}

#[derive(Clone, Debug)]
pub struct RequestLimitsConfig {
    pub json_bytes: u64,
    pub form_bytes: u64,
    pub string_bytes: u64,
    pub data_form_bytes: u64,
    pub file_bytes: u64,
}

#[derive(Clone, Debug)]
pub struct RateLimitBucketConfig {
    pub window_seconds: u64,
    pub max_requests: u64,
}

#[derive(Clone, Debug)]
pub struct ApiSecurityConfig {
    pub cors: CorsConfig,
    pub request_limits: RequestLimitsConfig,
    pub auth_rate_limit: RateLimitBucketConfig,
    pub webhook_rate_limit: RateLimitBucketConfig,
    pub ai_rate_limit: RateLimitBucketConfig,
    pub chat_write_rate_limit: RateLimitBucketConfig,
    pub sync_rate_limit: RateLimitBucketConfig,
}

#[derive(Clone, Debug)]
pub struct ApiConfig {
    pub runtime: RuntimeConfig,
    pub server: ServerConfig,
    pub security: ApiSecurityConfig,
    pub database: DatabaseConfig,
    pub redis: RedisConfig,
    pub supabase: SupabaseConfig,
    pub shopify: ShopifyConfig,
    pub ai_services: AiServicesConfig,
}

impl ApiConfig {
    pub fn from_env() -> Result<Self, ConfigError> {
        Ok(Self {
            runtime: runtime_config(),
            server: ServerConfig {
                host: std::env::var("API_HOST").unwrap_or_else(|_| "0.0.0.0".to_owned()),
                port: parse_or_default("API_PORT", 8000)?,
            },
            security: security_config()?,
            database: database_config()?,
            redis: redis_config()?,
            supabase: supabase_config()?,
            shopify: shopify_config()?,
            ai_services: ai_services_config()?,
        })
    }

    pub fn for_tests() -> Self {
        Self {
            runtime: RuntimeConfig {
                environment: "test".to_owned(),
                log_level: "debug".to_owned(),
                sentry_dsn: None,
            },
            server: ServerConfig {
                host: "127.0.0.1".to_owned(),
                port: 8000,
            },
            security: ApiSecurityConfig {
                cors: CorsConfig {
                    allowed_origins: vec![
                        "http://localhost:3000".to_owned(),
                        "http://localhost:5173".to_owned(),
                    ],
                    allow_credentials: true,
                    allowed_methods: vec![
                        "GET".to_owned(),
                        "POST".to_owned(),
                        "PATCH".to_owned(),
                        "OPTIONS".to_owned(),
                    ],
                    allowed_headers: vec![
                        "authorization".to_owned(),
                        "content-type".to_owned(),
                        "x-request-id".to_owned(),
                        "x-shop-id".to_owned(),
                        "x-actor-type".to_owned(),
                        "x-operator-id".to_owned(),
                        "x-widget-session-token".to_owned(),
                        "x-customer-id".to_owned(),
                    ],
                    exposed_headers: vec!["x-request-id".to_owned()],
                    max_age_seconds: 600,
                },
                request_limits: RequestLimitsConfig {
                    json_bytes: 1024 * 1024,
                    form_bytes: 256 * 1024,
                    string_bytes: 128 * 1024,
                    data_form_bytes: 512 * 1024,
                    file_bytes: 10 * 1024 * 1024,
                },
                auth_rate_limit: RateLimitBucketConfig {
                    window_seconds: 60,
                    max_requests: 2,
                },
                webhook_rate_limit: RateLimitBucketConfig {
                    window_seconds: 60,
                    max_requests: 4,
                },
                ai_rate_limit: RateLimitBucketConfig {
                    window_seconds: 60,
                    max_requests: 2,
                },
                chat_write_rate_limit: RateLimitBucketConfig {
                    window_seconds: 60,
                    max_requests: 3,
                },
                sync_rate_limit: RateLimitBucketConfig {
                    window_seconds: 60,
                    max_requests: 2,
                },
            },
            database: DatabaseConfig {
                url: "postgresql://localhost/test".to_owned(),
                max_connections: 1,
            },
            redis: RedisConfig {
                url: "redis://localhost:6379/0".to_owned(),
            },
            supabase: SupabaseConfig {
                project_url: "https://example.supabase.co".to_owned(),
                db_url: "postgresql://localhost/test".to_owned(),
                anon_key: "anon".to_owned(),
                service_role_key: "service-role".to_owned(),
                storage_bucket: "chat-attachments".to_owned(),
                attachment_max_size_bytes: 10 * 1024 * 1024,
                attachment_allowed_mime_types: vec![
                    "image/jpeg".to_owned(),
                    "image/png".to_owned(),
                    "application/pdf".to_owned(),
                ],
                attachment_signed_url_ttl_seconds: 3600,
                realtime: crate::RealtimeConfig {
                    url: "https://example.supabase.co/realtime/v1".to_owned(),
                    api_key: "realtime-key".to_owned(),
                    enabled: true,
                    jwt_secret: "test-realtime-jwt-secret".to_owned(),
                },
            },
            shopify: ShopifyConfig {
                api_key: "shopify-key".to_owned(),
                api_secret: "shopify-secret".to_owned(),
                scopes: vec!["read_products".to_owned()],
                app_base_url: "https://example.ngrok-free.app".to_owned(),
                theme_embed_handle: "zero_chat_embed".to_owned(),
                theme_extension_id: None,
                admin_api_version: "2025-10".to_owned(),
                auth_state_ttl_seconds: 300,
                webhook_queue_name: "shopify-webhooks".to_owned(),
                sync_queue_name: "shopify-sync".to_owned(),
                webhook_base_url: Some("https://example.ngrok-free.app".to_owned()),
                access_token_encryption_key_base64: "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY="
                    .to_owned(),
                post_install_redirect_path: "/app".to_owned(),
                admin_retry_max_attempts: 3,
                admin_retry_base_delay_ms: 250,
                admin_request_timeout_ms: 10_000,
            },
            ai_services: AiServicesConfig {
                auth_token: "test-token".to_owned(),
                policy: AiClientPolicyConfig {
                    request_timeout_ms: 8_000,
                    max_retries: 2,
                    retry_base_delay_ms: 250,
                    circuit_breaker_failure_threshold: 5,
                    circuit_breaker_open_ms: 30_000,
                },
                embeddings: crate::AiServiceConfig {
                    base_url: "http://localhost:8101".to_owned(),
                },
                semantic_search: crate::AiServiceConfig {
                    base_url: "http://localhost:8102".to_owned(),
                },
                intent: crate::AiServiceConfig {
                    base_url: "http://localhost:8103".to_owned(),
                },
                recommendation: crate::AiServiceConfig {
                    base_url: "http://localhost:8104".to_owned(),
                },
                document_processing: crate::AiServiceConfig {
                    base_url: "http://localhost:8105".to_owned(),
                },
            },
        }
    }
}

fn security_config() -> Result<ApiSecurityConfig, ConfigError> {
    Ok(ApiSecurityConfig {
        cors: CorsConfig {
            allowed_origins: split_csv_env(
                "CORS_ALLOWED_ORIGINS",
                "http://localhost:3000,http://localhost:5173",
            ),
            allow_credentials: bool_or_default("CORS_ALLOW_CREDENTIALS", true)?,
            allowed_methods: split_csv_env("CORS_ALLOWED_METHODS", "GET,POST,PATCH,OPTIONS"),
            allowed_headers: split_csv_env(
                "CORS_ALLOWED_HEADERS",
                "authorization,content-type,x-request-id,x-shop-id,x-actor-type,x-operator-id,x-widget-session-token,x-customer-id",
            ),
            exposed_headers: split_csv_env("CORS_EXPOSED_HEADERS", "x-request-id"),
            max_age_seconds: parse_or_default("CORS_MAX_AGE_SECONDS", 600)?,
        },
        request_limits: RequestLimitsConfig {
            json_bytes: parse_or_default("REQUEST_JSON_LIMIT_BYTES", 1024 * 1024)?,
            form_bytes: parse_or_default("REQUEST_FORM_LIMIT_BYTES", 256 * 1024)?,
            string_bytes: parse_or_default("REQUEST_STRING_LIMIT_BYTES", 128 * 1024)?,
            data_form_bytes: parse_or_default("REQUEST_DATA_FORM_LIMIT_BYTES", 512 * 1024)?,
            file_bytes: parse_or_default("REQUEST_FILE_LIMIT_BYTES", 10 * 1024 * 1024)?,
        },
        auth_rate_limit: RateLimitBucketConfig {
            window_seconds: parse_or_default("RATE_LIMIT_AUTH_WINDOW_SECONDS", 60)?,
            max_requests: parse_or_default("RATE_LIMIT_AUTH_MAX_REQUESTS", 30)?,
        },
        webhook_rate_limit: RateLimitBucketConfig {
            window_seconds: parse_or_default("RATE_LIMIT_WEBHOOK_WINDOW_SECONDS", 60)?,
            max_requests: parse_or_default("RATE_LIMIT_WEBHOOK_MAX_REQUESTS", 120)?,
        },
        ai_rate_limit: RateLimitBucketConfig {
            window_seconds: parse_or_default("RATE_LIMIT_AI_WINDOW_SECONDS", 60)?,
            max_requests: parse_or_default("RATE_LIMIT_AI_MAX_REQUESTS", 60)?,
        },
        chat_write_rate_limit: RateLimitBucketConfig {
            window_seconds: parse_or_default("RATE_LIMIT_CHAT_WRITE_WINDOW_SECONDS", 60)?,
            max_requests: parse_or_default("RATE_LIMIT_CHAT_WRITE_MAX_REQUESTS", 120)?,
        },
        sync_rate_limit: RateLimitBucketConfig {
            window_seconds: parse_or_default("RATE_LIMIT_SYNC_WINDOW_SECONDS", 60)?,
            max_requests: parse_or_default("RATE_LIMIT_SYNC_MAX_REQUESTS", 20)?,
        },
    })
}

fn split_csv_env(key: &str, default: &str) -> Vec<String> {
    std::env::var(key)
        .unwrap_or_else(|_| default.to_owned())
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::ApiConfig;
    use std::sync::{Mutex, OnceLock};

    static ENV_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

    fn env_lock() -> std::sync::MutexGuard<'static, ()> {
        ENV_LOCK
            .get_or_init(|| Mutex::new(()))
            .lock()
            .expect("env lock")
    }

    fn required_keys() -> &'static [&'static str] {
        &[
            "APP_ENV",
            "APP_LOG_LEVEL",
            "API_HOST",
            "API_PORT",
            "CORS_ALLOWED_ORIGINS",
            "CORS_ALLOW_CREDENTIALS",
            "CORS_ALLOWED_METHODS",
            "CORS_ALLOWED_HEADERS",
            "CORS_EXPOSED_HEADERS",
            "CORS_MAX_AGE_SECONDS",
            "REQUEST_JSON_LIMIT_BYTES",
            "REQUEST_FORM_LIMIT_BYTES",
            "REQUEST_STRING_LIMIT_BYTES",
            "REQUEST_DATA_FORM_LIMIT_BYTES",
            "REQUEST_FILE_LIMIT_BYTES",
            "RATE_LIMIT_AUTH_WINDOW_SECONDS",
            "RATE_LIMIT_AUTH_MAX_REQUESTS",
            "RATE_LIMIT_WEBHOOK_WINDOW_SECONDS",
            "RATE_LIMIT_WEBHOOK_MAX_REQUESTS",
            "RATE_LIMIT_AI_WINDOW_SECONDS",
            "RATE_LIMIT_AI_MAX_REQUESTS",
            "RATE_LIMIT_CHAT_WRITE_WINDOW_SECONDS",
            "RATE_LIMIT_CHAT_WRITE_MAX_REQUESTS",
            "RATE_LIMIT_SYNC_WINDOW_SECONDS",
            "RATE_LIMIT_SYNC_MAX_REQUESTS",
            "SUPABASE_DB_URL",
            "SUPABASE_DB_MAX_CONNECTIONS",
            "SUPABASE_PROJECT_URL",
            "SUPABASE_ANON_KEY",
            "SUPABASE_SERVICE_ROLE_KEY",
            "SUPABASE_STORAGE_BUCKET",
            "ATTACHMENT_MAX_SIZE_BYTES",
            "ATTACHMENT_ALLOWED_MIME_TYPES",
            "ATTACHMENT_SIGNED_URL_TTL_SECONDS",
            "SUPABASE_REALTIME_URL",
            "SUPABASE_REALTIME_API_KEY",
            "SUPABASE_REALTIME_ENABLED",
            "REDIS_URL",
            "SHOPIFY_API_KEY",
            "SHOPIFY_API_SECRET",
            "SHOPIFY_SCOPES",
            "SHOPIFY_APP_BASE_URL",
            "SHOPIFY_ADMIN_API_VERSION",
            "SHOPIFY_AUTH_STATE_TTL_SECONDS",
            "SHOPIFY_WEBHOOK_QUEUE_NAME",
            "SHOPIFY_SYNC_QUEUE_NAME",
            "SHOPIFY_WEBHOOK_BASE_URL",
            "SHOPIFY_ACCESS_TOKEN_ENCRYPTION_KEY_BASE64",
            "SHOPIFY_POST_INSTALL_REDIRECT_PATH",
            "SHOPIFY_ADMIN_RETRY_MAX_ATTEMPTS",
            "SHOPIFY_ADMIN_RETRY_BASE_DELAY_MS",
            "SHOPIFY_ADMIN_REQUEST_TIMEOUT_MS",
            "INTERNAL_AI_AUTH_TOKEN",
            "EMBEDDINGS_SERVICE_URL",
            "SEMANTIC_SEARCH_SERVICE_URL",
            "INTENT_SERVICE_URL",
            "RECOMMENDATION_SERVICE_URL",
            "DOCUMENT_PROCESSING_SERVICE_URL",
        ]
    }

    fn clear_env() {
        for key in required_keys() {
            std::env::remove_var(key);
        }
    }

    fn set_valid_env() {
        std::env::set_var("APP_ENV", "test");
        std::env::set_var("APP_LOG_LEVEL", "debug");
        std::env::set_var("API_HOST", "127.0.0.1");
        std::env::set_var("API_PORT", "9000");
        std::env::set_var(
            "CORS_ALLOWED_ORIGINS",
            "http://localhost:3000,http://localhost:5173",
        );
        std::env::set_var("CORS_ALLOW_CREDENTIALS", "true");
        std::env::set_var("CORS_ALLOWED_METHODS", "GET,POST,PATCH,OPTIONS");
        std::env::set_var(
            "CORS_ALLOWED_HEADERS",
            "authorization,content-type,x-request-id,x-shop-id",
        );
        std::env::set_var("CORS_EXPOSED_HEADERS", "x-request-id");
        std::env::set_var("CORS_MAX_AGE_SECONDS", "900");
        std::env::set_var("REQUEST_JSON_LIMIT_BYTES", "2097152");
        std::env::set_var("REQUEST_FORM_LIMIT_BYTES", "262144");
        std::env::set_var("REQUEST_STRING_LIMIT_BYTES", "131072");
        std::env::set_var("REQUEST_DATA_FORM_LIMIT_BYTES", "524288");
        std::env::set_var("REQUEST_FILE_LIMIT_BYTES", "10485760");
        std::env::set_var("RATE_LIMIT_AUTH_WINDOW_SECONDS", "60");
        std::env::set_var("RATE_LIMIT_AUTH_MAX_REQUESTS", "30");
        std::env::set_var("RATE_LIMIT_WEBHOOK_WINDOW_SECONDS", "60");
        std::env::set_var("RATE_LIMIT_WEBHOOK_MAX_REQUESTS", "200");
        std::env::set_var("RATE_LIMIT_AI_WINDOW_SECONDS", "60");
        std::env::set_var("RATE_LIMIT_AI_MAX_REQUESTS", "80");
        std::env::set_var("RATE_LIMIT_CHAT_WRITE_WINDOW_SECONDS", "60");
        std::env::set_var("RATE_LIMIT_CHAT_WRITE_MAX_REQUESTS", "150");
        std::env::set_var("RATE_LIMIT_SYNC_WINDOW_SECONDS", "60");
        std::env::set_var("RATE_LIMIT_SYNC_MAX_REQUESTS", "25");
        std::env::set_var("SUPABASE_DB_URL", "postgresql://localhost/bootstrap");
        std::env::set_var("SUPABASE_DB_MAX_CONNECTIONS", "12");
        std::env::set_var("SUPABASE_PROJECT_URL", "https://example.supabase.co");
        std::env::set_var("SUPABASE_ANON_KEY", "anon-key");
        std::env::set_var("SUPABASE_SERVICE_ROLE_KEY", "service-role-key");
        std::env::set_var("SUPABASE_STORAGE_BUCKET", "attachments");
        std::env::set_var("ATTACHMENT_MAX_SIZE_BYTES", "15728640");
        std::env::set_var(
            "ATTACHMENT_ALLOWED_MIME_TYPES",
            "image/jpeg,image/png,application/pdf",
        );
        std::env::set_var("ATTACHMENT_SIGNED_URL_TTL_SECONDS", "1800");
        std::env::set_var(
            "SUPABASE_REALTIME_URL",
            "https://example.supabase.co/realtime/v1",
        );
        std::env::set_var("SUPABASE_REALTIME_API_KEY", "realtime-key");
        std::env::set_var("SUPABASE_REALTIME_ENABLED", "true");
        std::env::set_var("SUPABASE_JWT_SECRET", "test-realtime-jwt-secret");
        std::env::set_var("REDIS_URL", "redis://localhost:6379/0");
        std::env::set_var("SHOPIFY_API_KEY", "shopify-key");
        std::env::set_var("SHOPIFY_API_SECRET", "shopify-secret");
        std::env::set_var("SHOPIFY_SCOPES", "read_products,read_customers");
        std::env::set_var("SHOPIFY_APP_BASE_URL", "https://example.ngrok-free.app");
        std::env::set_var("SHOPIFY_THEME_EMBED_HANDLE", "zero_chat_embed");
        std::env::set_var("SHOPIFY_THEME_EXTENSION_ID", "shopify-extension-id");
        std::env::set_var("SHOPIFY_ADMIN_API_VERSION", "2025-10");
        std::env::set_var("SHOPIFY_AUTH_STATE_TTL_SECONDS", "600");
        std::env::set_var("SHOPIFY_WEBHOOK_QUEUE_NAME", "shopify-webhooks");
        std::env::set_var("SHOPIFY_SYNC_QUEUE_NAME", "shopify-sync");
        std::env::set_var("SHOPIFY_WEBHOOK_BASE_URL", "https://example.ngrok-free.app");
        std::env::set_var(
            "SHOPIFY_ACCESS_TOKEN_ENCRYPTION_KEY_BASE64",
            "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=",
        );
        std::env::set_var("SHOPIFY_POST_INSTALL_REDIRECT_PATH", "/embedded");
        std::env::set_var("SHOPIFY_ADMIN_RETRY_MAX_ATTEMPTS", "4");
        std::env::set_var("SHOPIFY_ADMIN_RETRY_BASE_DELAY_MS", "500");
        std::env::set_var("SHOPIFY_ADMIN_REQUEST_TIMEOUT_MS", "12000");
        std::env::set_var("INTERNAL_AI_AUTH_TOKEN", "internal-token");
        std::env::set_var("EMBEDDINGS_SERVICE_URL", "http://localhost:8101");
        std::env::set_var("SEMANTIC_SEARCH_SERVICE_URL", "http://localhost:8102");
        std::env::set_var("INTENT_SERVICE_URL", "http://localhost:8103");
        std::env::set_var("RECOMMENDATION_SERVICE_URL", "http://localhost:8104");
        std::env::set_var("DOCUMENT_PROCESSING_SERVICE_URL", "http://localhost:8105");
    }

    #[test]
    fn api_config_loads_from_env() {
        let _guard = env_lock();
        clear_env();
        set_valid_env();

        let config = ApiConfig::from_env().expect("api config");

        assert_eq!(config.runtime.environment, "test");
        assert_eq!(config.server.host, "127.0.0.1");
        assert_eq!(config.server.port, 9000);
        assert_eq!(
            config.security.cors.allowed_origins,
            vec![
                "http://localhost:3000".to_owned(),
                "http://localhost:5173".to_owned(),
            ]
        );
        assert_eq!(config.security.cors.max_age_seconds, 900);
        assert_eq!(config.security.request_limits.json_bytes, 2_097_152);
        assert_eq!(config.security.webhook_rate_limit.max_requests, 200);
        assert_eq!(config.database.max_connections, 12);
        assert_eq!(config.supabase.project_url, "https://example.supabase.co");
        assert_eq!(config.supabase.attachment_max_size_bytes, 15_728_640);
        assert_eq!(config.supabase.attachment_signed_url_ttl_seconds, 1800);
        assert_eq!(
            config.supabase.realtime.jwt_secret,
            "test-realtime-jwt-secret"
        );
        assert_eq!(config.redis.url, "redis://localhost:6379/0");
        assert_eq!(
            config.shopify.scopes,
            vec!["read_products".to_owned(), "read_customers".to_owned()]
        );
        assert_eq!(
            config.shopify.app_base_url,
            "https://example.ngrok-free.app"
        );
        assert_eq!(config.shopify.theme_embed_handle, "zero_chat_embed");
        assert_eq!(
            config.shopify.theme_extension_id.as_deref(),
            Some("shopify-extension-id")
        );
        assert_eq!(config.shopify.admin_api_version, "2025-10");
        assert_eq!(config.shopify.auth_state_ttl_seconds, 600);
        assert_eq!(config.shopify.webhook_queue_name, "shopify-webhooks");
        assert_eq!(config.shopify.sync_queue_name, "shopify-sync");
        assert_eq!(
            config.shopify.webhook_base_url.as_deref(),
            Some("https://example.ngrok-free.app")
        );
        assert_eq!(config.shopify.post_install_redirect_path, "/embedded");
        assert_eq!(config.shopify.admin_retry_max_attempts, 4);
        assert_eq!(config.shopify.admin_retry_base_delay_ms, 500);
        assert_eq!(config.shopify.admin_request_timeout_ms, 12_000);
        assert_eq!(config.ai_services.intent.base_url, "http://localhost:8103");

        clear_env();
    }
}
