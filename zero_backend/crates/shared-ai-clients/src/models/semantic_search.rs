use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SemanticSearchFilters {
    pub category: Option<String>,
    pub collection_id: Option<String>,
    pub collection_handle: Option<String>,
    pub min_price: Option<f64>,
    pub max_price: Option<f64>,
    pub available: Option<bool>,
    pub tag: Option<String>,
    pub sku: Option<String>,
    pub title: Option<String>,
    pub metafield_key: Option<String>,
    pub metafield_value: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SemanticSearchRequest {
    pub shop_id: String,
    pub query_text: Option<String>,
    pub conversation_id: Option<String>,
    pub message_id: Option<String>,
    pub customer_id: Option<String>,
    pub top_k: Option<i32>,
    #[serde(default)]
    pub filters: SemanticSearchFilters,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SemanticSearchItem {
    pub product_id: String,
    pub shopify_product_id: String,
    pub title: String,
    pub handle: Option<String>,
    pub vendor: Option<String>,
    pub category: Option<String>,
    pub available_for_sale: bool,
    pub price_min_amount: Option<f64>,
    pub price_max_amount: Option<f64>,
    pub currency_code: Option<String>,
    pub image_url: Option<String>,
    pub online_store_url: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub similarity_score: f64,
    pub ranking_score: f64,
    pub match_reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SemanticSearchResponse {
    pub query_text: String,
    pub items: Vec<SemanticSearchItem>,
    pub top_k: i32,
}
