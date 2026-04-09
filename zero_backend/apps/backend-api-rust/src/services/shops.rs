use crate::{
    error::{ApiError, ApiResult},
    repositories::{ShopRepository, UpsertShopInstallationRecord},
    services::cache::AppCache,
};
use chrono::{DateTime, Utc};
use serde_json::Value;
use shared_domain::Shop;
use tracing::warn;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ShopInstallationRecord {
    pub shop_domain: String,
    pub shopify_shop_id: Option<String>,
    pub shop_name: Option<String>,
    pub shop_email: Option<String>,
    pub shop_owner_name: Option<String>,
    pub timezone: Option<String>,
    pub currency_code: Option<String>,
    pub locale: Option<String>,
    pub shopify_plan_name: Option<String>,
    pub access_token_encrypted: String,
    pub scopes: Vec<String>,
    pub installation_payload: Value,
    pub settings: Value,
    pub installed_at: DateTime<Utc>,
}

#[derive(Clone)]
pub struct ShopService {
    repository: ShopRepository,
    cache: Option<AppCache>,
}

impl ShopService {
    pub fn new(repository: ShopRepository, cache: Option<AppCache>) -> Self {
        Self { repository, cache }
    }

    pub async fn get_by_id(&self, shop_id: Uuid) -> ApiResult<Shop> {
        if let Some(cache) = &self.cache {
            match cache.get_shop_by_id(shop_id).await {
                Ok(Some(shop)) => return Ok(shop),
                Ok(None) => {}
                Err(error) => {
                    warn!(
                        shop_id = %shop_id,
                        error = %error,
                        "shop cache lookup by id failed; falling back to database"
                    );
                }
            }
        }

        self.repository
            .find_by_id(shop_id)
            .await?
            .ok_or_else(|| ApiError::NotFound(format!("shop `{shop_id}` not found")))
            .and_then(|shop| async_cache_shop(&self.cache, &shop).map(|_| shop))
    }

    pub async fn get_by_domain(&self, shop_domain: &str) -> ApiResult<Shop> {
        let normalized_domain = shop_domain.trim();
        if normalized_domain.is_empty() {
            return Err(ApiError::validation("shop_domain cannot be empty"));
        }

        if let Some(cache) = &self.cache {
            match cache.get_shop_by_domain(normalized_domain).await {
                Ok(Some(shop)) => return Ok(shop),
                Ok(None) => {}
                Err(error) => {
                    warn!(
                        shop_domain = normalized_domain,
                        error = %error,
                        "shop cache lookup by domain failed; falling back to database"
                    );
                }
            }
        }

        self.repository
            .find_by_domain(normalized_domain)
            .await?
            .ok_or_else(|| ApiError::NotFound(format!("shop `{normalized_domain}` not found")))
            .and_then(|shop| async_cache_shop(&self.cache, &shop).map(|_| shop))
    }

    pub async fn upsert_installation(&self, record: ShopInstallationRecord) -> ApiResult<Shop> {
        let repository_record = UpsertShopInstallationRecord {
            shop_domain: record.shop_domain,
            shopify_shop_id: record.shopify_shop_id,
            shop_name: record.shop_name,
            shop_email: record.shop_email,
            shop_owner_name: record.shop_owner_name,
            timezone: record.timezone,
            currency_code: record.currency_code,
            locale: record.locale,
            shopify_plan_name: record.shopify_plan_name,
            access_token_encrypted: record.access_token_encrypted,
            scopes: record.scopes,
            installation_payload: record.installation_payload,
            settings: record.settings,
            installed_at: record.installed_at,
        };

        let shop = self
            .repository
            .upsert_installation(&repository_record)
            .await
            .map_err(ApiError::from)?;
        invalidate_shop_cache(&self.cache, &shop).await?;
        async_cache_shop(&self.cache, &shop)?;
        Ok(shop)
    }

    pub async fn mark_uninstalled(&self, shop_domain: &str, at: DateTime<Utc>) -> ApiResult<Shop> {
        let shop = self
            .repository
            .mark_uninstalled(shop_domain, at)
            .await?
            .ok_or_else(|| ApiError::NotFound(format!("shop `{shop_domain}` not found")))?;
        invalidate_shop_cache(&self.cache, &shop).await?;
        async_cache_shop(&self.cache, &shop)?;
        Ok(shop)
    }

    pub async fn mark_catalog_synced(&self, shop_id: Uuid, at: DateTime<Utc>) -> ApiResult<Shop> {
        let shop = self
            .repository
            .touch_catalog_sync_at(shop_id, at)
            .await?
            .ok_or_else(|| ApiError::NotFound(format!("shop `{shop_id}` not found")))?;
        invalidate_shop_cache(&self.cache, &shop).await?;
        async_cache_shop(&self.cache, &shop)?;
        Ok(shop)
    }

    pub async fn mark_customer_synced(&self, shop_id: Uuid, at: DateTime<Utc>) -> ApiResult<Shop> {
        let shop = self
            .repository
            .touch_customer_sync_at(shop_id, at)
            .await?
            .ok_or_else(|| ApiError::NotFound(format!("shop `{shop_id}` not found")))?;
        invalidate_shop_cache(&self.cache, &shop).await?;
        async_cache_shop(&self.cache, &shop)?;
        Ok(shop)
    }
}

async fn invalidate_shop_cache(cache: &Option<AppCache>, shop: &Shop) -> ApiResult<()> {
    if let Some(cache) = cache {
        cache
            .invalidate_shop(shop.id, &shop.shop_domain)
            .await
            .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?;
    }

    Ok(())
}

fn async_cache_shop(cache: &Option<AppCache>, shop: &Shop) -> ApiResult<()> {
    if let Some(cache) = cache {
        let shop = shop.clone();
        let cache = cache.clone();
        tokio::spawn(async move {
            let _ = cache.set_shop(&shop).await;
        });
    }

    Ok(())
}
