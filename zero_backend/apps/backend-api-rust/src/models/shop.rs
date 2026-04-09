use chrono::{DateTime, Utc};
use serde::Serialize;
use shared_domain::Shop;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
pub struct ShopResponse {
    pub id: Uuid,
    pub shop_domain: String,
    pub shopify_shop_id: Option<String>,
    pub status: String,
    pub shop_name: Option<String>,
    pub shop_email: Option<String>,
    pub currency_code: Option<String>,
    pub locale: Option<String>,
    pub installed_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<Shop> for ShopResponse {
    fn from(value: Shop) -> Self {
        Self {
            id: value.id,
            shop_domain: value.shop_domain,
            shopify_shop_id: value.shopify_shop_id,
            status: value.status.to_string(),
            shop_name: value.shop_name,
            shop_email: value.shop_email,
            currency_code: value.currency_code,
            locale: value.locale,
            installed_at: value.installed_at,
            updated_at: value.updated_at,
        }
    }
}
