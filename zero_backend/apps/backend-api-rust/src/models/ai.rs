use rocket::form::FromForm;
use serde::Serialize;
use shared_ai_clients::{
    IntentAnalysisResponse, RecommendationResponse, SemanticSearchFilters, SemanticSearchRequest,
    SemanticSearchResponse,
};
use uuid::Uuid;

use crate::{
    error::{ApiError, ApiResult},
    models::common::trim_to_option,
    services::ai::{
        IntentOrchestrationResult, ProductReindexOrchestrationResult,
        RecommendationOrchestrationResult, SemanticSearchOrchestrationResult,
    },
};

#[derive(Debug, Clone, FromForm)]
pub struct SemanticSearchQuery {
    pub query_text: Option<String>,
    pub conversation_id: Option<String>,
    pub message_id: Option<String>,
    pub customer_id: Option<String>,
    pub top_k: Option<i32>,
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

impl SemanticSearchQuery {
    pub fn into_request(self, shop_id: Uuid) -> ApiResult<SemanticSearchRequest> {
        if let (Some(min_price), Some(max_price)) = (self.min_price, self.max_price) {
            if min_price > max_price {
                return Err(ApiError::validation(
                    "min_price cannot be greater than max_price",
                ));
            }
        }

        if let Some(top_k) = self.top_k {
            if top_k <= 0 {
                return Err(ApiError::validation("top_k must be greater than zero"));
            }
        }

        Ok(SemanticSearchRequest {
            shop_id: shop_id.to_string(),
            query_text: trim_to_option(self.query_text),
            conversation_id: parse_optional_uuid(self.conversation_id, "conversation_id")?,
            message_id: parse_optional_uuid(self.message_id, "message_id")?,
            customer_id: parse_optional_uuid(self.customer_id, "customer_id")?,
            top_k: self.top_k,
            filters: SemanticSearchFilters {
                category: trim_to_option(self.category),
                collection_id: parse_optional_uuid(self.collection_id, "collection_id")?,
                collection_handle: trim_to_option(self.collection_handle),
                min_price: self.min_price,
                max_price: self.max_price,
                available: self.available,
                tag: trim_to_option(self.tag),
                sku: trim_to_option(self.sku),
                title: trim_to_option(self.title),
                metafield_key: trim_to_option(self.metafield_key),
                metafield_value: trim_to_option(self.metafield_value),
            },
        })
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SemanticSearchApiResponse {
    pub ai_request_id: Uuid,
    pub result: SemanticSearchResponse,
}

impl From<SemanticSearchOrchestrationResult> for SemanticSearchApiResponse {
    fn from(value: SemanticSearchOrchestrationResult) -> Self {
        Self {
            ai_request_id: value.ai_request.id,
            result: value.response,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct IntentAnalysisApiResponse {
    pub ai_request_id: Uuid,
    pub result: IntentAnalysisResponse,
}

impl From<IntentOrchestrationResult> for IntentAnalysisApiResponse {
    fn from(value: IntentOrchestrationResult) -> Self {
        Self {
            ai_request_id: value.ai_request.id,
            result: value.response,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct RecommendationApiResponse {
    pub ai_request_id: Uuid,
    pub result: RecommendationResponse,
}

impl From<RecommendationOrchestrationResult> for RecommendationApiResponse {
    fn from(value: RecommendationOrchestrationResult) -> Self {
        Self {
            ai_request_id: value.ai_request.id,
            result: value.response,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ProductReindexApiResponse {
    pub ai_request_id: Uuid,
    pub product_id: Uuid,
    pub model_name: String,
    pub embedding_dimension: usize,
    pub latency_ms: i32,
}

impl From<ProductReindexOrchestrationResult> for ProductReindexApiResponse {
    fn from(value: ProductReindexOrchestrationResult) -> Self {
        Self {
            ai_request_id: value.ai_request.id,
            product_id: value.product_id,
            model_name: value.model_name,
            embedding_dimension: value.embedding_dimension,
            latency_ms: value.latency_ms,
        }
    }
}

fn parse_optional_uuid(value: Option<String>, field: &str) -> ApiResult<Option<String>> {
    value
        .map(|candidate| {
            candidate
                .parse::<Uuid>()
                .map(|uuid| uuid.to_string())
                .map_err(|_| ApiError::validation(format!("invalid {field}")))
        })
        .transpose()
}
