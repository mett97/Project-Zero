use crate::{
    error::{ApiError, ApiResult},
    services::{ShopInstallationRecord, ShopService},
};
use anyhow::Result;
use async_trait::async_trait;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::json;
use shared_config::ShopifyConfig;
use shared_redis::RedisStore;
use shared_shopify::{
    build_authorize_url, generate_state_token, validate_shop_domain, verify_query_hmac,
    AccessTokenCipher, AccessTokenGrant, GraphqlWebhookRegistration, ShopifyClient, WebhookTopic,
};
use std::sync::Arc;
use url::form_urlencoded::byte_serialize;

#[derive(Debug, Clone)]
pub struct BeginInstallParams {
    pub shop_domain: String,
}

#[derive(Debug, Clone)]
pub struct CallbackValidationParams {
    pub shop_domain: String,
    pub code: String,
    pub state: String,
    pub host: Option<String>,
    pub timestamp: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ValidatedInstallCallback {
    pub shop_domain: String,
    pub code: String,
}

#[derive(Debug, Clone)]
pub struct CompletedInstallation {
    pub redirect_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingInstallState {
    pub shop_domain: String,
}

#[async_trait]
pub trait OAuthStateStore: Send + Sync {
    async fn save(
        &self,
        state: &str,
        payload: &PendingInstallState,
        ttl_seconds: u64,
    ) -> Result<()>;
    async fn consume(&self, state: &str) -> Result<Option<PendingInstallState>>;
}

#[async_trait]
pub trait ShopifyAdminApi: Send + Sync {
    async fn exchange_access_token(
        &self,
        shop_domain: &str,
        code: &str,
    ) -> Result<AccessTokenGrant>;

    async fn register_webhook(
        &self,
        shop_domain: &str,
        access_token: &str,
        topic: WebhookTopic,
        callback_url: &str,
    ) -> Result<GraphqlWebhookRegistration>;
}

#[derive(Clone)]
pub struct RedisOAuthStateStore {
    redis: RedisStore,
}

impl RedisOAuthStateStore {
    pub fn new(redis: RedisStore) -> Self {
        Self { redis }
    }
}

#[async_trait]
impl OAuthStateStore for RedisOAuthStateStore {
    async fn save(
        &self,
        state: &str,
        payload: &PendingInstallState,
        ttl_seconds: u64,
    ) -> Result<()> {
        self.redis
            .set_json_with_ttl(&state_key(state), payload, ttl_seconds)
            .await
    }

    async fn consume(&self, state: &str) -> Result<Option<PendingInstallState>> {
        self.redis.consume_json(&state_key(state)).await
    }
}

#[derive(Clone)]
struct SharedShopifyAdminApi {
    client: ShopifyClient,
}

impl SharedShopifyAdminApi {
    fn new(client: ShopifyClient) -> Self {
        Self { client }
    }
}

#[async_trait]
impl ShopifyAdminApi for SharedShopifyAdminApi {
    async fn exchange_access_token(
        &self,
        shop_domain: &str,
        code: &str,
    ) -> Result<AccessTokenGrant> {
        self.client
            .exchange_access_token(shop_domain, code)
            .await
            .map_err(Into::into)
    }

    async fn register_webhook(
        &self,
        shop_domain: &str,
        access_token: &str,
        topic: WebhookTopic,
        callback_url: &str,
    ) -> Result<GraphqlWebhookRegistration> {
        self.client
            .register_webhook(shop_domain, access_token, topic, callback_url)
            .await
            .map_err(Into::into)
    }
}

#[derive(Clone)]
pub struct ShopifyCallbackValidator {
    api_secret: String,
    state_store: Arc<dyn OAuthStateStore>,
}

impl ShopifyCallbackValidator {
    pub fn new(api_secret: String, state_store: Arc<dyn OAuthStateStore>) -> Self {
        Self {
            api_secret,
            state_store,
        }
    }

    pub async fn begin_installation(
        &self,
        config: &ShopifyConfig,
        params: BeginInstallParams,
        raw_query: &str,
    ) -> ApiResult<String> {
        let shop_domain = normalize_shop_domain(&params.shop_domain)?;

        if let Some(provided_hmac) = extract_hmac(raw_query) {
            let valid = verify_query_hmac(&self.api_secret, raw_query, &provided_hmac)
                .map_err(|error| ApiError::Unauthorized(error.to_string()))?;
            if !valid {
                return Err(ApiError::Unauthorized(
                    "invalid shopify installation signature".to_owned(),
                ));
            }
        }

        let state = generate_state_token();
        self.state_store
            .save(
                &state,
                &PendingInstallState {
                    shop_domain: shop_domain.clone(),
                },
                config.auth_state_ttl_seconds,
            )
            .await
            .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?;

        Ok(build_authorize_url(
            &shop_domain,
            &config.api_key,
            &config.scopes,
            &callback_redirect_uri(config),
            &state,
        ))
    }

    pub async fn validate_callback(
        &self,
        params: CallbackValidationParams,
        raw_query: &str,
        provided_hmac: &str,
    ) -> ApiResult<ValidatedInstallCallback> {
        let shop_domain = normalize_shop_domain(&params.shop_domain)?;

        let valid = verify_query_hmac(&self.api_secret, raw_query, provided_hmac)
            .map_err(|error| ApiError::Unauthorized(error.to_string()))?;
        if !valid {
            return Err(ApiError::Unauthorized(
                "invalid shopify callback signature".to_owned(),
            ));
        }

        let Some(saved_state) = self
            .state_store
            .consume(&params.state)
            .await
            .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?
        else {
            return Err(ApiError::validation("invalid or expired oauth state"));
        };

        if saved_state.shop_domain != shop_domain {
            return Err(ApiError::validation(
                "oauth state does not match requested shop",
            ));
        }

        if params.code.trim().is_empty() {
            return Err(ApiError::validation("code is required"));
        }

        Ok(ValidatedInstallCallback {
            shop_domain,
            code: params.code,
        })
    }
}

#[derive(Clone)]
pub struct ShopifyAuthService {
    config: ShopifyConfig,
    shops: ShopService,
    validator: ShopifyCallbackValidator,
    shopify_api: Arc<dyn ShopifyAdminApi>,
    token_cipher: Arc<dyn AccessTokenCipher>,
}

impl ShopifyAuthService {
    pub fn new(
        config: ShopifyConfig,
        shops: ShopService,
        state_store: Arc<dyn OAuthStateStore>,
        shopify_api: Arc<ShopifyClient>,
        token_cipher: Arc<dyn AccessTokenCipher>,
    ) -> Self {
        let adapter: Arc<dyn ShopifyAdminApi> =
            Arc::new(SharedShopifyAdminApi::new((*shopify_api).clone()));

        Self {
            validator: ShopifyCallbackValidator::new(config.api_secret.clone(), state_store),
            config,
            shops,
            shopify_api: adapter,
            token_cipher,
        }
    }

    pub fn with_api(
        config: ShopifyConfig,
        shops: ShopService,
        state_store: Arc<dyn OAuthStateStore>,
        shopify_api: Arc<dyn ShopifyAdminApi>,
        token_cipher: Arc<dyn AccessTokenCipher>,
    ) -> Self {
        Self {
            validator: ShopifyCallbackValidator::new(config.api_secret.clone(), state_store),
            config,
            shops,
            shopify_api,
            token_cipher,
        }
    }

    pub async fn begin_installation(
        &self,
        params: BeginInstallParams,
        raw_query: &str,
    ) -> ApiResult<String> {
        self.validator
            .begin_installation(&self.config, params, raw_query)
            .await
    }

    pub async fn validate_callback(
        &self,
        params: CallbackValidationParams,
        raw_query: &str,
        provided_hmac: &str,
    ) -> ApiResult<ValidatedInstallCallback> {
        self.validator
            .validate_callback(params, raw_query, provided_hmac)
            .await
    }

    pub async fn complete_installation(
        &self,
        callback: ValidatedInstallCallback,
    ) -> ApiResult<CompletedInstallation> {
        let token_grant = self
            .shopify_api
            .exchange_access_token(&callback.shop_domain, &callback.code)
            .await
            .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?;

        let encrypted_token = self
            .token_cipher
            .encrypt(&token_grant.access_token)
            .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?;

        let granted_scopes = token_grant
            .scope
            .clone()
            .map(|scope| {
                scope
                    .split(',')
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .filter(|scopes| !scopes.is_empty())
            .unwrap_or_else(|| self.config.scopes.clone());

        let installed_at = Utc::now();
        let shop = self
            .shops
            .upsert_installation(ShopInstallationRecord {
                shop_domain: callback.shop_domain.clone(),
                shopify_shop_id: None,
                shop_name: None,
                shop_email: None,
                shop_owner_name: None,
                timezone: None,
                currency_code: None,
                locale: None,
                shopify_plan_name: None,
                access_token_encrypted: encrypted_token,
                scopes: granted_scopes,
                installation_payload: json!({
                    "granted_scope": token_grant.scope,
                    "installed_via": "oauth_callback",
                    "completed_at": installed_at,
                }),
                settings: json!({}),
                installed_at,
            })
            .await?;

        for topic in WebhookTopic::REQUIRED_TOPICS {
            self.shopify_api
                .register_webhook(
                    &callback.shop_domain,
                    &token_grant.access_token,
                    topic,
                    &webhook_callback_url(&self.config, topic),
                )
                .await
                .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?;
        }

        let redirect_url = append_query_parameter(
            &post_install_redirect_url(&self.config),
            "shop",
            &shop.shop_domain,
        );

        Ok(CompletedInstallation { redirect_url })
    }
}

fn state_key(state: &str) -> String {
    format!("shopify:oauth:state:{state}")
}

fn extract_hmac(raw_query: &str) -> Option<String> {
    raw_query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key == "hmac").then(|| value.to_owned())
    })
}

fn normalize_shop_domain(shop_domain: &str) -> ApiResult<String> {
    let normalized = shop_domain.trim().to_ascii_lowercase();
    if !validate_shop_domain(&normalized) {
        return Err(ApiError::validation("invalid Shopify shop domain"));
    }

    Ok(normalized)
}

fn callback_redirect_uri(config: &ShopifyConfig) -> String {
    format!(
        "{}/auth/shopify/callback",
        config.app_base_url.trim_end_matches('/')
    )
}

fn webhook_callback_url(config: &ShopifyConfig, topic: WebhookTopic) -> String {
    let base = config
        .webhook_base_url
        .as_deref()
        .unwrap_or(&config.app_base_url);

    format!(
        "{}/auth/shopify/webhooks/{}",
        base.trim_end_matches('/'),
        topic.as_path()
    )
}

fn post_install_redirect_url(config: &ShopifyConfig) -> String {
    if config.post_install_redirect_path.starts_with("http://")
        || config.post_install_redirect_path.starts_with("https://")
    {
        return config.post_install_redirect_path.clone();
    }

    format!(
        "{}{}",
        config.app_base_url.trim_end_matches('/'),
        config.post_install_redirect_path
    )
}

fn append_query_parameter(url: &str, key: &str, value: &str) -> String {
    let separator = if url.contains('?') { '&' } else { '?' };
    format!(
        "{url}{separator}{key}={}",
        byte_serialize(value.as_bytes()).collect::<String>()
    )
}

#[cfg(test)]
mod tests {
    use super::{
        BeginInstallParams, CallbackValidationParams, OAuthStateStore, PendingInstallState,
        ShopifyCallbackValidator,
    };
    use anyhow::Result;
    use async_trait::async_trait;
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    use shared_config::ApiConfig;
    use std::{
        collections::HashMap,
        sync::{Arc, Mutex},
    };

    #[derive(Default)]
    struct InMemoryStateStore {
        values: Mutex<HashMap<String, PendingInstallState>>,
    }

    #[async_trait]
    impl OAuthStateStore for InMemoryStateStore {
        async fn save(
            &self,
            state: &str,
            payload: &PendingInstallState,
            _ttl_seconds: u64,
        ) -> Result<()> {
            self.values
                .lock()
                .expect("state lock")
                .insert(state.to_owned(), payload.clone());
            Ok(())
        }

        async fn consume(&self, state: &str) -> Result<Option<PendingInstallState>> {
            Ok(self.values.lock().expect("state lock").remove(state))
        }
    }

    #[tokio::test]
    async fn validates_callback_hmac_and_state() {
        let state_store: Arc<dyn OAuthStateStore> = Arc::new(InMemoryStateStore::default());
        state_store
            .save(
                "state-1",
                &PendingInstallState {
                    shop_domain: "test-shop.myshopify.com".to_owned(),
                },
                300,
            )
            .await
            .expect("state saved");

        let raw_query =
            "code=code-1&host=host-1&shop=test-shop.myshopify.com&state=state-1&timestamp=1";
        let mut mac = Hmac::<Sha256>::new_from_slice(b"shopify-secret").expect("mac");
        mac.update(raw_query.as_bytes());
        let hmac = hex::encode(mac.finalize().into_bytes());

        let validator =
            ShopifyCallbackValidator::new("shopify-secret".to_owned(), state_store.clone());

        let validated = validator
            .validate_callback(
                CallbackValidationParams {
                    shop_domain: "test-shop.myshopify.com".to_owned(),
                    code: "code-1".to_owned(),
                    state: "state-1".to_owned(),
                    host: Some("host-1".to_owned()),
                    timestamp: Some("1".to_owned()),
                },
                raw_query,
                &hmac,
            )
            .await
            .expect("validated");

        assert_eq!(validated.shop_domain, "test-shop.myshopify.com");
        assert_eq!(validated.code, "code-1");

        let consumed_again = state_store
            .consume("state-1")
            .await
            .expect("consumed again");
        assert!(consumed_again.is_none());
    }

    #[tokio::test]
    async fn begin_installation_builds_authorize_url_and_persists_state() {
        let state_store: Arc<dyn OAuthStateStore> = Arc::new(InMemoryStateStore::default());
        let validator =
            ShopifyCallbackValidator::new("shopify-secret".to_owned(), state_store.clone());
        let config = ApiConfig::for_tests().shopify;

        let redirect_url = validator
            .begin_installation(
                &config,
                BeginInstallParams {
                    shop_domain: "test-shop.myshopify.com".to_owned(),
                },
                "",
            )
            .await
            .expect("authorization url");

        assert!(redirect_url.starts_with("https://test-shop.myshopify.com/admin/oauth/authorize?"));
        assert!(redirect_url.contains("client_id=shopify-key"));
        assert!(redirect_url.contains("state="));

        let state = redirect_url
            .split("state=")
            .nth(1)
            .expect("state parameter")
            .split('&')
            .next()
            .expect("state value");

        let saved = state_store.consume(state).await.expect("saved state");
        assert_eq!(
            saved.expect("state payload").shop_domain,
            "test-shop.myshopify.com"
        );
    }

    #[tokio::test]
    async fn rejects_mismatched_state_shop() {
        let state_store: Arc<dyn OAuthStateStore> = Arc::new(InMemoryStateStore::default());
        state_store
            .save(
                "state-2",
                &PendingInstallState {
                    shop_domain: "shop-a.myshopify.com".to_owned(),
                },
                300,
            )
            .await
            .expect("state saved");

        let raw_query =
            "code=code-2&host=host-2&shop=shop-b.myshopify.com&state=state-2&timestamp=1";
        let mut mac = Hmac::<Sha256>::new_from_slice(b"shopify-secret").expect("mac");
        mac.update(raw_query.as_bytes());
        let hmac = hex::encode(mac.finalize().into_bytes());

        let validator = ShopifyCallbackValidator::new("shopify-secret".to_owned(), state_store);
        let error = validator
            .validate_callback(
                CallbackValidationParams {
                    shop_domain: "shop-b.myshopify.com".to_owned(),
                    code: "code-2".to_owned(),
                    state: "state-2".to_owned(),
                    host: Some("host-2".to_owned()),
                    timestamp: Some("1".to_owned()),
                },
                raw_query,
                &hmac,
            )
            .await
            .expect_err("must fail");

        assert_eq!(
            error.to_string(),
            "oauth state does not match requested shop"
        );
    }
}
