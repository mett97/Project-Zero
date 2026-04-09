use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecommendationMessageInput {
    pub sender_type: String,
    pub message_type: String,
    pub body_text: Option<String>,
    #[serde(default)]
    pub payload: Value,
    #[serde(default)]
    pub metadata: Value,
    pub sent_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RecommendationCustomerContext {
    pub id: Option<String>,
    pub email: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub preferences: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RecommendationShopContext {
    pub id: Option<String>,
    pub shop_domain: Option<String>,
    pub shop_name: Option<String>,
    pub currency_code: Option<String>,
    pub locale: Option<String>,
    #[serde(default)]
    pub settings: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecommendationRequest {
    pub conversation_id: Option<String>,
    pub shop_id: Option<String>,
    pub customer_id: Option<String>,
    #[serde(default)]
    pub messages: Vec<RecommendationMessageInput>,
    pub customer_context: Option<RecommendationCustomerContext>,
    pub shop_context: Option<RecommendationShopContext>,
    #[serde(default)]
    pub candidate_products: Vec<Value>,
    #[serde(default)]
    pub product_ids: Vec<String>,
    pub top_k: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionRecommendationRequest {
    pub shop_id: String,
    pub session_token: String,
    pub customer_id: Option<String>,
    pub top_k: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecommendationItem {
    pub product_id: String,
    pub shopify_product_id: Option<String>,
    pub title: String,
    pub handle: Option<String>,
    pub image_url: Option<String>,
    pub online_store_url: Option<String>,
    pub available_for_sale: bool,
    pub price_min_amount: Option<f64>,
    pub price_max_amount: Option<f64>,
    pub currency_code: Option<String>,
    pub score: f64,
    pub source: String,
    #[serde(default)]
    pub reasons: Vec<String>,
    #[serde(default)]
    pub matched_signals: Vec<String>,
    pub primary_variant_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecommendationResponse {
    pub conversation_id: Option<String>,
    pub shop_id: String,
    pub primary_intent: String,
    pub intent_confidence: f64,
    pub query_text: String,
    #[serde(default)]
    pub recommendations: Vec<RecommendationItem>,
}
