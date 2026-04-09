mod error;
mod http;
pub mod models;

use shared_config::AiServicesConfig;

pub use error::AiServiceError;
pub use http::{InternalServiceClient, ServiceCall};
pub use models::*;

#[derive(Clone)]
pub struct AiServiceClients {
    pub embeddings: InternalServiceClient,
    pub semantic_search: InternalServiceClient,
    pub intent: InternalServiceClient,
    pub recommendation: InternalServiceClient,
    pub document_processing: InternalServiceClient,
}

impl AiServiceClients {
    pub fn new(config: &AiServicesConfig) -> Result<Self, AiServiceError> {
        Ok(Self {
            embeddings: InternalServiceClient::new(
                "embeddings-service",
                &config.embeddings,
                &config.auth_token,
                config.policy.clone(),
            )?,
            semantic_search: InternalServiceClient::new(
                "semantic-search-service",
                &config.semantic_search,
                &config.auth_token,
                config.policy.clone(),
            )?,
            intent: InternalServiceClient::new(
                "intent-service",
                &config.intent,
                &config.auth_token,
                config.policy.clone(),
            )?,
            recommendation: InternalServiceClient::new(
                "recommendation-service",
                &config.recommendation,
                &config.auth_token,
                config.policy.clone(),
            )?,
            document_processing: InternalServiceClient::new(
                "document-processing-service",
                &config.document_processing,
                &config.auth_token,
                config.policy.clone(),
            )?,
        })
    }

    pub async fn embed_products(
        &self,
        request: &ProductEmbeddingBatchRequest,
    ) -> Result<ServiceCall<ProductEmbeddingBatchResponse>, AiServiceError> {
        self.embeddings.post_json("/embed/products", request).await
    }

    pub async fn embed_query(
        &self,
        request: &QueryEmbeddingRequest,
    ) -> Result<ServiceCall<QueryEmbeddingResponse>, AiServiceError> {
        self.embeddings.post_json("/embed/query", request).await
    }

    pub async fn generate_embedding(
        &self,
        request: &WorkerEmbeddingRequest,
    ) -> Result<ServiceCall<WorkerEmbeddingResponse>, AiServiceError> {
        self.embeddings
            .post_json("/v1/embeddings/generate", request)
            .await
    }

    pub async fn semantic_search_products(
        &self,
        request: &SemanticSearchRequest,
    ) -> Result<ServiceCall<SemanticSearchResponse>, AiServiceError> {
        self.semantic_search
            .post_json("/semantic-search/products", request)
            .await
    }

    pub async fn analyze_intent(
        &self,
        request: &IntentAnalysisRequest,
    ) -> Result<ServiceCall<IntentAnalysisResponse>, AiServiceError> {
        self.intent.post_json("/intent/analyze", request).await
    }

    pub async fn conversation_recommendations(
        &self,
        conversation_id: &str,
        request: &RecommendationRequest,
    ) -> Result<ServiceCall<RecommendationResponse>, AiServiceError> {
        self.recommendation
            .post_json(
                &format!("/recommendations/conversation/{conversation_id}"),
                request,
            )
            .await
    }

    pub async fn top_3_recommendations(
        &self,
        request: &RecommendationRequest,
    ) -> Result<ServiceCall<RecommendationResponse>, AiServiceError> {
        self.recommendation
            .post_json("/v1/recommendations/top-3", request)
            .await
    }

    pub async fn session_recommendations(
        &self,
        request: &SessionRecommendationRequest,
    ) -> Result<ServiceCall<RecommendationResponse>, AiServiceError> {
        self.recommendation
            .post_json("/recommendations/session", request)
            .await
    }

    pub async fn extract_document(
        &self,
        request: &DocumentExtractionRequest,
    ) -> Result<ServiceCall<DocumentExtractionResponse>, AiServiceError> {
        self.document_processing
            .post_json("/documents/extract", request)
            .await
    }
}
