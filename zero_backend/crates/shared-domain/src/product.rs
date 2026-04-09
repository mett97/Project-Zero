use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Product {
    pub id: Uuid,
    pub shop_id: Uuid,
    pub shopify_product_id: String,
    pub handle: Option<String>,
    pub title: String,
    pub body_html: String,
    pub vendor: Option<String>,
    pub product_type: Option<String>,
    pub category: Option<String>,
    pub status: String,
    pub available_for_sale: bool,
    pub price_min_amount: Option<f64>,
    pub price_max_amount: Option<f64>,
    pub currency_code: Option<String>,
    pub image_url: Option<String>,
    pub online_store_url: Option<String>,
    pub tags: Vec<String>,
    pub metafields: Value,
    pub source_text: String,
    pub product_payload: Value,
    pub shopify_updated_at: Option<DateTime<Utc>>,
    pub archived_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductVariant {
    pub id: Uuid,
    pub shop_id: Uuid,
    pub product_id: Uuid,
    pub shopify_variant_id: String,
    pub title: String,
    pub sku: Option<String>,
    pub barcode: Option<String>,
    pub option_values: Value,
    pub price_amount: Option<f64>,
    pub compare_at_amount: Option<f64>,
    pub currency_code: Option<String>,
    pub available_for_sale: bool,
    pub inventory_quantity: Option<i32>,
    pub image_url: Option<String>,
    pub metafields: Value,
    pub archived_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductCollection {
    pub id: Uuid,
    pub shop_id: Uuid,
    pub shopify_collection_id: String,
    pub collection_type: String,
    pub handle: Option<String>,
    pub title: String,
    pub description_html: String,
    pub image_url: Option<String>,
    pub rules: Value,
    pub metafields: Value,
    pub archived_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
