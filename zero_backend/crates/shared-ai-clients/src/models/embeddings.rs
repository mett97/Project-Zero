use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VariantEmbeddingInput {
    pub id: Option<String>,
    pub title: Option<String>,
    pub sku: Option<String>,
    pub available_for_sale: Option<bool>,
    pub price_amount: Option<f64>,
    pub currency_code: Option<String>,
    #[serde(default)]
    pub metafields: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductEmbeddingInput {
    pub product_id: Option<String>,
    pub shop_id: Option<String>,
    pub title: String,
    pub handle: Option<String>,
    pub body_html: Option<String>,
    pub vendor: Option<String>,
    pub product_type: Option<String>,
    pub category: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub metafields: Value,
    #[serde(default)]
    pub variants: Vec<VariantEmbeddingInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductEmbeddingBatchRequest {
    pub products: Vec<ProductEmbeddingInput>,
    pub model_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbeddedProduct {
    pub product_id: Option<String>,
    pub canonical_text: String,
    pub embedding: Vec<f32>,
    pub dimension: usize,
    pub model_name: String,
    pub provider: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductEmbeddingBatchResponse {
    pub items: Vec<EmbeddedProduct>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryEmbeddingRequest {
    pub query: String,
    pub model_name: Option<String>,
    #[serde(default)]
    pub context: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryEmbeddingResponse {
    pub query: String,
    pub embedding: Vec<f32>,
    pub dimension: usize,
    pub model_name: String,
    pub provider: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkerEmbeddingRequest {
    pub shop_id: String,
    pub product_id: String,
    pub source_text: String,
    pub model_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkerEmbeddingResponse {
    pub embedding: Vec<f32>,
    pub model_name: String,
}
