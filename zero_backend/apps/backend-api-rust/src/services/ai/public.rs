use async_trait::async_trait;
use shared_ai_clients::{AiServiceClients, SemanticSearchRequest};
use uuid::Uuid;

use crate::{
    error::{ApiError, ApiResult},
    guards::AuthenticatedActor,
    repositories::RepositoryContainer,
    services::{
        access::require_operator,
        ai::{
            intent::{IntentOrchestrationResult, IntentOrchestrationService},
            recommendations::{
                RecommendationOrchestrationResult, RecommendationOrchestrationService,
            },
            reindex::{ProductReindexOrchestrationResult, ProductReindexOrchestrationService},
            semantic::{SemanticSearchOrchestrationResult, SemanticSearchOrchestrationService},
        },
    },
};

#[async_trait]
pub trait AiPublicService: Send + Sync {
    async fn semantic_search(
        &self,
        actor: &AuthenticatedActor,
        request: SemanticSearchRequest,
    ) -> ApiResult<SemanticSearchOrchestrationResult>;

    async fn conversation_intent(
        &self,
        actor: &AuthenticatedActor,
        conversation_id: Uuid,
    ) -> ApiResult<IntentOrchestrationResult>;

    async fn conversation_suggestions(
        &self,
        actor: &AuthenticatedActor,
        conversation_id: Uuid,
    ) -> ApiResult<RecommendationOrchestrationResult>;

    async fn widget_session_recommendations(
        &self,
        actor: &AuthenticatedActor,
    ) -> ApiResult<RecommendationOrchestrationResult>;

    async fn reindex_product(
        &self,
        actor: &AuthenticatedActor,
        product_id: Uuid,
    ) -> ApiResult<ProductReindexOrchestrationResult>;
}

#[derive(Clone)]
pub struct LiveAiPublicService {
    semantic: SemanticSearchOrchestrationService,
    intent: IntentOrchestrationService,
    recommendations: RecommendationOrchestrationService,
    reindex: ProductReindexOrchestrationService,
}

impl LiveAiPublicService {
    pub fn new(repositories: &RepositoryContainer, ai_clients: AiServiceClients) -> Self {
        Self {
            semantic: SemanticSearchOrchestrationService::new(
                repositories.ai_requests.clone(),
                ai_clients.clone(),
            ),
            intent: IntentOrchestrationService::new(
                repositories.ai_requests.clone(),
                ai_clients.clone(),
                repositories.conversations.clone(),
                repositories.messages.clone(),
            ),
            recommendations: RecommendationOrchestrationService::new(
                repositories.ai_requests.clone(),
                ai_clients.clone(),
                repositories.conversations.clone(),
                repositories.messages.clone(),
            ),
            reindex: ProductReindexOrchestrationService::new(
                repositories.ai_requests.clone(),
                ai_clients,
                repositories.products.clone(),
            ),
        }
    }
}

#[async_trait]
impl AiPublicService for LiveAiPublicService {
    async fn semantic_search(
        &self,
        actor: &AuthenticatedActor,
        request: SemanticSearchRequest,
    ) -> ApiResult<SemanticSearchOrchestrationResult> {
        require_operator(actor)?;
        self.semantic
            .search(actor.shop_id, actor.operator_id(), request)
            .await
    }

    async fn conversation_intent(
        &self,
        actor: &AuthenticatedActor,
        conversation_id: Uuid,
    ) -> ApiResult<IntentOrchestrationResult> {
        self.intent
            .analyze_conversation(actor, conversation_id)
            .await
    }

    async fn conversation_suggestions(
        &self,
        actor: &AuthenticatedActor,
        conversation_id: Uuid,
    ) -> ApiResult<RecommendationOrchestrationResult> {
        self.recommendations
            .suggest_for_conversation(actor, conversation_id)
            .await
    }

    async fn widget_session_recommendations(
        &self,
        actor: &AuthenticatedActor,
    ) -> ApiResult<RecommendationOrchestrationResult> {
        self.recommendations.suggest_for_session(actor).await
    }

    async fn reindex_product(
        &self,
        actor: &AuthenticatedActor,
        product_id: Uuid,
    ) -> ApiResult<ProductReindexOrchestrationResult> {
        require_operator(actor)?;
        self.reindex.reindex_product(actor, product_id).await
    }
}

#[derive(Clone, Default)]
pub struct NoopAiPublicService;

#[async_trait]
impl AiPublicService for NoopAiPublicService {
    async fn semantic_search(
        &self,
        _actor: &AuthenticatedActor,
        _request: SemanticSearchRequest,
    ) -> ApiResult<SemanticSearchOrchestrationResult> {
        Err(ApiError::DependencyUnavailable(
            "AI public service not initialized".to_owned(),
        ))
    }

    async fn conversation_intent(
        &self,
        _actor: &AuthenticatedActor,
        _conversation_id: Uuid,
    ) -> ApiResult<IntentOrchestrationResult> {
        Err(ApiError::DependencyUnavailable(
            "AI public service not initialized".to_owned(),
        ))
    }

    async fn conversation_suggestions(
        &self,
        _actor: &AuthenticatedActor,
        _conversation_id: Uuid,
    ) -> ApiResult<RecommendationOrchestrationResult> {
        Err(ApiError::DependencyUnavailable(
            "AI public service not initialized".to_owned(),
        ))
    }

    async fn widget_session_recommendations(
        &self,
        _actor: &AuthenticatedActor,
    ) -> ApiResult<RecommendationOrchestrationResult> {
        Err(ApiError::DependencyUnavailable(
            "AI public service not initialized".to_owned(),
        ))
    }

    async fn reindex_product(
        &self,
        _actor: &AuthenticatedActor,
        _product_id: Uuid,
    ) -> ApiResult<ProductReindexOrchestrationResult> {
        Err(ApiError::DependencyUnavailable(
            "AI public service not initialized".to_owned(),
        ))
    }
}
