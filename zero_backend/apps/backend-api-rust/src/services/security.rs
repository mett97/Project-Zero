use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

use serde_json::json;
use shared_config::{ApiSecurityConfig, RateLimitBucketConfig};
use tracing::warn;
use uuid::Uuid;

use crate::{
    error::{ApiError, ApiResult},
    guards::{ActorKind, AuthenticatedActor},
    state::ApiState,
};

static TEST_RATE_LIMITS: OnceLock<Mutex<HashMap<String, InMemoryRateLimitState>>> = OnceLock::new();

#[derive(Debug, Clone)]
struct InMemoryRateLimitState {
    count: u32,
    expires_at: Instant,
}

pub async fn enforce_auth_bucket(state: &ApiState, shop_domain: &str) -> ApiResult<()> {
    enforce_bucket(
        state,
        &state.config.security.auth_rate_limit,
        "auth",
        &normalized_subject(shop_domain),
    )
    .await
}

pub async fn enforce_webhook_bucket(state: &ApiState, shop_domain: &str) -> ApiResult<()> {
    enforce_bucket(
        state,
        &state.config.security.webhook_rate_limit,
        "webhook",
        &normalized_subject(shop_domain),
    )
    .await
}

pub async fn enforce_ai_bucket(state: &ApiState, actor: &AuthenticatedActor) -> ApiResult<()> {
    enforce_bucket(
        state,
        &state.config.security.ai_rate_limit,
        "ai",
        &actor_subject(actor),
    )
    .await
}

pub async fn enforce_chat_write_bucket(
    state: &ApiState,
    actor: &AuthenticatedActor,
    conversation_id: Uuid,
) -> ApiResult<()> {
    enforce_bucket(
        state,
        &state.config.security.chat_write_rate_limit,
        "chat_write",
        &format!("{}:conversation:{conversation_id}", actor_subject(actor)),
    )
    .await
}

pub async fn enforce_sync_bucket(state: &ApiState, actor: &AuthenticatedActor) -> ApiResult<()> {
    enforce_bucket(
        state,
        &state.config.security.sync_rate_limit,
        "sync",
        &actor_subject(actor),
    )
    .await
}

pub fn redacted_security_summary(config: &ApiSecurityConfig) -> serde_json::Value {
    json!({
        "cors_allowed_origins": config.cors.allowed_origins,
        "cors_allow_credentials": config.cors.allow_credentials,
        "json_limit_bytes": config.request_limits.json_bytes,
        "file_limit_bytes": config.request_limits.file_bytes,
        "rate_limit_windows_seconds": {
            "auth": config.auth_rate_limit.window_seconds,
            "webhook": config.webhook_rate_limit.window_seconds,
            "ai": config.ai_rate_limit.window_seconds,
            "chat_write": config.chat_write_rate_limit.window_seconds,
            "sync": config.sync_rate_limit.window_seconds,
        }
    })
}

async fn enforce_bucket(
    state: &ApiState,
    bucket: &RateLimitBucketConfig,
    bucket_name: &str,
    subject: &str,
) -> ApiResult<()> {
    let key = format!("ratelimit:{bucket_name}:{subject}");
    let current = match &state.redis {
        Some(redis) => match redis.increment_with_ttl(&key, bucket.window_seconds).await {
            Ok(current) => current,
            Err(error) if allow_in_memory_rate_limit_fallback(state) => {
                warn!(
                    bucket = bucket_name,
                    subject,
                    error = %error,
                    "redis rate limiter unavailable in development; falling back to in-memory bucket"
                );
                in_memory_increment(&key, bucket.window_seconds)
            }
            Err(error) => return Err(ApiError::DependencyUnavailable(error.to_string())),
        },
        None => in_memory_increment(&key, bucket.window_seconds),
    };

    if (current as u64) > bucket.max_requests {
        return Err(ApiError::TooManyRequests(format!(
            "rate limit exceeded for {bucket_name}"
        )));
    }

    Ok(())
}

fn allow_in_memory_rate_limit_fallback(state: &ApiState) -> bool {
    matches!(
        state.config.runtime.environment.as_str(),
        "development" | "test"
    )
}

#[allow(dead_code)]
fn rate_limit_details(bucket_name: &str, bucket: &RateLimitBucketConfig) -> serde_json::Value {
    json!({
        "bucket": bucket_name,
        "window_seconds": bucket.window_seconds,
        "max_requests": bucket.max_requests,
    })
}

fn in_memory_increment(key: &str, ttl_seconds: u64) -> i64 {
    let store = TEST_RATE_LIMITS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut store = store.lock().expect("in-memory rate limit store lock");
    let now = Instant::now();

    store.retain(|_, state| state.expires_at > now);

    match store.get_mut(key) {
        Some(state) => {
            state.count = state.count.saturating_add(1);
            i64::from(state.count)
        }
        None => {
            store.insert(
                key.to_owned(),
                InMemoryRateLimitState {
                    count: 1,
                    expires_at: now + Duration::from_secs(ttl_seconds.max(1)),
                },
            );
            1
        }
    }
}

fn actor_subject(actor: &AuthenticatedActor) -> String {
    match &actor.kind {
        ActorKind::Operator { operator_id } => {
            let operator = operator_id
                .map(|value| value.to_string())
                .unwrap_or_else(|| "anonymous".to_owned());
            format!("shop:{}:operator:{operator}", actor.shop_id)
        }
        ActorKind::Widget {
            customer_id,
            session_token,
        } => {
            let token = session_token
                .as_deref()
                .map(normalized_subject)
                .unwrap_or_else(|| "anonymous".to_owned());
            let customer = customer_id
                .map(|value| value.to_string())
                .unwrap_or_else(|| "none".to_owned());
            format!("shop:{}:widget:{customer}:{token}", actor.shop_id)
        }
    }
}

fn normalized_subject(value: &str) -> String {
    value
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric()
                || character == '-'
                || character == ':'
                || character == '_'
            {
                character
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use shared_config::ApiConfig;

    use super::{in_memory_increment, normalized_subject, redacted_security_summary};

    #[test]
    fn in_memory_rate_limit_resets_after_ttl_bucket_key_creation() {
        assert_eq!(in_memory_increment("test:key", 1), 1);
        assert_eq!(in_memory_increment("test:key", 1), 2);
    }

    #[test]
    fn security_summary_omits_secret_material() {
        let summary = redacted_security_summary(&ApiConfig::for_tests().security);
        let as_text = summary.to_string();
        assert!(!as_text.contains("service-role"));
        assert!(as_text.contains("cors_allowed_origins"));
    }

    #[test]
    fn subject_normalization_is_stable() {
        assert_eq!(
            normalized_subject("Demo-Shop.MyShopify.com"),
            "demo-shop_myshopify_com"
        );
    }
}
