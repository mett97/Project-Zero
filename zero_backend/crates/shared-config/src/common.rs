use crate::env::{bool_or_default, optional, parse_or_default, required, ConfigError};

#[derive(Clone, Debug)]
pub struct RuntimeConfig {
    pub environment: String,
    pub log_level: String,
    pub sentry_dsn: Option<String>,
}

#[derive(Clone, Debug)]
pub struct DatabaseConfig {
    pub url: String,
    pub max_connections: u32,
}

#[derive(Clone, Debug)]
pub struct RedisConfig {
    pub url: String,
}

#[derive(Clone, Debug)]
pub struct SupabaseConfig {
    pub project_url: String,
    pub db_url: String,
    pub anon_key: String,
    pub service_role_key: String,
    pub storage_bucket: String,
    pub attachment_max_size_bytes: u64,
    pub attachment_allowed_mime_types: Vec<String>,
    pub attachment_signed_url_ttl_seconds: u64,
    pub realtime: RealtimeConfig,
}

#[derive(Clone, Debug)]
pub struct RealtimeConfig {
    pub url: String,
    pub api_key: String,
    pub enabled: bool,
    pub jwt_secret: String,
}

#[derive(Clone, Debug)]
pub struct ShopifyConfig {
    pub api_key: String,
    pub api_secret: String,
    pub scopes: Vec<String>,
    pub app_base_url: String,
    pub theme_embed_handle: String,
    pub theme_extension_id: Option<String>,
    pub admin_api_version: String,
    pub auth_state_ttl_seconds: u64,
    pub webhook_queue_name: String,
    pub sync_queue_name: String,
    pub webhook_base_url: Option<String>,
    pub access_token_encryption_key_base64: String,
    pub post_install_redirect_path: String,
    pub admin_retry_max_attempts: usize,
    pub admin_retry_base_delay_ms: u64,
    pub admin_request_timeout_ms: u64,
}

#[derive(Clone, Debug)]
pub struct AiServiceConfig {
    pub base_url: String,
}

#[derive(Clone, Debug)]
pub struct AiClientPolicyConfig {
    pub request_timeout_ms: u64,
    pub max_retries: usize,
    pub retry_base_delay_ms: u64,
    pub circuit_breaker_failure_threshold: u32,
    pub circuit_breaker_open_ms: u64,
}

#[derive(Clone, Debug)]
pub struct AiServicesConfig {
    pub auth_token: String,
    pub policy: AiClientPolicyConfig,
    pub embeddings: AiServiceConfig,
    pub semantic_search: AiServiceConfig,
    pub intent: AiServiceConfig,
    pub recommendation: AiServiceConfig,
    pub document_processing: AiServiceConfig,
}

pub fn runtime_config() -> RuntimeConfig {
    RuntimeConfig {
        environment: std::env::var("APP_ENV").unwrap_or_else(|_| "development".to_owned()),
        log_level: std::env::var("APP_LOG_LEVEL").unwrap_or_else(|_| "info".to_owned()),
        sentry_dsn: optional("SENTRY_DSN"),
    }
}

pub fn database_config() -> Result<DatabaseConfig, ConfigError> {
    Ok(DatabaseConfig {
        url: required("SUPABASE_DB_URL")?,
        max_connections: parse_or_default("SUPABASE_DB_MAX_CONNECTIONS", 10)?,
    })
}

pub fn redis_config() -> Result<RedisConfig, ConfigError> {
    Ok(RedisConfig {
        url: required("REDIS_URL")?,
    })
}

pub fn supabase_config() -> Result<SupabaseConfig, ConfigError> {
    Ok(SupabaseConfig {
        project_url: required("SUPABASE_PROJECT_URL")?,
        db_url: required("SUPABASE_DB_URL")?,
        anon_key: required("SUPABASE_ANON_KEY")?,
        service_role_key: required("SUPABASE_SERVICE_ROLE_KEY")?,
        storage_bucket: required("SUPABASE_STORAGE_BUCKET")?,
        attachment_max_size_bytes: parse_or_default("ATTACHMENT_MAX_SIZE_BYTES", 10 * 1024 * 1024)?,
        attachment_allowed_mime_types: std::env::var("ATTACHMENT_ALLOWED_MIME_TYPES")
            .unwrap_or_else(|_| {
                "image/jpeg,image/png,image/webp,application/pdf,text/plain".to_owned()
            })
            .split(',')
            .map(str::trim)
            .filter(|mime| !mime.is_empty())
            .map(str::to_owned)
            .collect(),
        attachment_signed_url_ttl_seconds: parse_or_default(
            "ATTACHMENT_SIGNED_URL_TTL_SECONDS",
            3600,
        )?,
        realtime: RealtimeConfig {
            url: required("SUPABASE_REALTIME_URL")?,
            api_key: required("SUPABASE_REALTIME_API_KEY")?,
            enabled: bool_or_default("SUPABASE_REALTIME_ENABLED", true)?,
            jwt_secret: required("SUPABASE_JWT_SECRET")?,
        },
    })
}

pub fn shopify_config() -> Result<ShopifyConfig, ConfigError> {
    Ok(ShopifyConfig {
        api_key: required("SHOPIFY_API_KEY")?,
        api_secret: required("SHOPIFY_API_SECRET")?,
        scopes: required("SHOPIFY_SCOPES")?
            .split(',')
            .map(str::trim)
            .filter(|scope| !scope.is_empty())
            .map(str::to_owned)
            .collect(),
        app_base_url: required("SHOPIFY_APP_BASE_URL")?,
        theme_embed_handle: std::env::var("SHOPIFY_THEME_EMBED_HANDLE")
            .unwrap_or_else(|_| "zero_chat_embed".to_owned()),
        theme_extension_id: optional("SHOPIFY_THEME_EXTENSION_ID"),
        admin_api_version: required("SHOPIFY_ADMIN_API_VERSION")?,
        auth_state_ttl_seconds: parse_or_default("SHOPIFY_AUTH_STATE_TTL_SECONDS", 300)?,
        webhook_queue_name: required("SHOPIFY_WEBHOOK_QUEUE_NAME")?,
        sync_queue_name: std::env::var("SHOPIFY_SYNC_QUEUE_NAME")
            .unwrap_or_else(|_| "shopify-sync".to_owned()),
        webhook_base_url: optional("SHOPIFY_WEBHOOK_BASE_URL"),
        access_token_encryption_key_base64: required("SHOPIFY_ACCESS_TOKEN_ENCRYPTION_KEY_BASE64")?,
        post_install_redirect_path: std::env::var("SHOPIFY_POST_INSTALL_REDIRECT_PATH")
            .unwrap_or_else(|_| "/app".to_owned()),
        admin_retry_max_attempts: parse_or_default("SHOPIFY_ADMIN_RETRY_MAX_ATTEMPTS", 3)?,
        admin_retry_base_delay_ms: parse_or_default("SHOPIFY_ADMIN_RETRY_BASE_DELAY_MS", 250)?,
        admin_request_timeout_ms: parse_or_default("SHOPIFY_ADMIN_REQUEST_TIMEOUT_MS", 10_000)?,
    })
}

pub fn ai_services_config() -> Result<AiServicesConfig, ConfigError> {
    Ok(AiServicesConfig {
        auth_token: required("INTERNAL_AI_AUTH_TOKEN")?,
        policy: AiClientPolicyConfig {
            request_timeout_ms: parse_or_default("AI_CLIENT_TIMEOUT_MS", 8_000)?,
            max_retries: parse_or_default("AI_CLIENT_MAX_RETRIES", 2)?,
            retry_base_delay_ms: parse_or_default("AI_CLIENT_RETRY_BASE_DELAY_MS", 250)?,
            circuit_breaker_failure_threshold: parse_or_default(
                "AI_CLIENT_CIRCUIT_BREAKER_FAILURE_THRESHOLD",
                5,
            )?,
            circuit_breaker_open_ms: parse_or_default("AI_CLIENT_CIRCUIT_BREAKER_OPEN_MS", 30_000)?,
        },
        embeddings: AiServiceConfig {
            base_url: required("EMBEDDINGS_SERVICE_URL")?,
        },
        semantic_search: AiServiceConfig {
            base_url: required("SEMANTIC_SEARCH_SERVICE_URL")?,
        },
        intent: AiServiceConfig {
            base_url: required("INTENT_SERVICE_URL")?,
        },
        recommendation: AiServiceConfig {
            base_url: required("RECOMMENDATION_SERVICE_URL")?,
        },
        document_processing: AiServiceConfig {
            base_url: required("DOCUMENT_PROCESSING_SERVICE_URL")?,
        },
    })
}
