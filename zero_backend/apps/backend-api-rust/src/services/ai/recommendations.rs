use crate::{
    error::{ApiError, ApiResult},
    guards::AuthenticatedActor,
    repositories::{AiRequestRepository, ConversationRepository, MessageRepository},
    services::{
        access::authorize_conversation_access,
        ai::{
            audit::{AiAuditService, StartAiRequest},
            semantic::map_ai_service_error,
        },
    },
};
use serde_json::json;
use shared_ai_clients::{
    AiServiceClients, AiServiceError, RecommendationRequest, RecommendationResponse,
    SessionRecommendationRequest,
};
use shared_domain::AiRequest;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct RecommendationOrchestrationResult {
    pub ai_request: AiRequest,
    pub response: RecommendationResponse,
}

#[derive(Clone)]
pub struct RecommendationOrchestrationService {
    audit: AiAuditService,
    ai_clients: AiServiceClients,
    conversations: ConversationRepository,
    messages: MessageRepository,
}

impl RecommendationOrchestrationService {
    pub fn new(
        repository: AiRequestRepository,
        ai_clients: AiServiceClients,
        conversations: ConversationRepository,
        messages: MessageRepository,
    ) -> Self {
        Self {
            audit: AiAuditService::new(repository),
            ai_clients,
            conversations,
            messages,
        }
    }

    pub async fn suggest_for_conversation(
        &self,
        actor: &AuthenticatedActor,
        conversation_id: Uuid,
    ) -> ApiResult<RecommendationOrchestrationResult> {
        let requested_by_operator_id = actor.operator_id();
        let conversation = self
            .conversations
            .find_by_id(actor.shop_id, conversation_id)
            .await?
            .ok_or_else(|| {
                ApiError::NotFound(format!("conversation `{conversation_id}` not found"))
            })?;
        authorize_conversation_access(actor, &conversation)?;

        let messages = self
            .messages
            .list_by_conversation(actor.shop_id, conversation.id, 20)
            .await?;
        let request = RecommendationRequest {
            conversation_id: Some(conversation.id.to_string()),
            shop_id: Some(conversation.shop_id.to_string()),
            customer_id: conversation.customer_id.map(|value| value.to_string()),
            messages: vec![],
            customer_context: None,
            shop_context: None,
            candidate_products: vec![],
            product_ids: vec![],
            top_k: 3,
        };
        let request_payload =
            serde_json::to_value(&request).map_err(|error| ApiError::Internal(error.into()))?;
        let ai_request = self
            .audit
            .start_request(StartAiRequest {
                shop_id: actor.shop_id,
                conversation_id: Some(conversation.id),
                message_id: messages.last().map(|message| message.id),
                customer_id: conversation.customer_id,
                requested_by_operator_id,
                service_name: self.ai_clients.recommendation.name.to_owned(),
                request_type: "recommendations".to_owned(),
                model_name: None,
                idempotency_key: None,
                input_payload: request_payload,
            })
            .await?;

        match self
            .ai_clients
            .conversation_recommendations(&conversation.id.to_string(), &request)
            .await
        {
            Ok(call) => {
                let ai_request = self
                    .audit
                    .mark_succeeded(
                        actor.shop_id,
                        ai_request.id,
                        &call.response_json,
                        None,
                        call.latency_ms,
                    )
                    .await?;
                Ok(RecommendationOrchestrationResult {
                    ai_request,
                    response: call.payload,
                })
            }
            Err(error) => {
                let error_payload = json!({
                    "service_name": error.service_name(),
                    "status_code": error.status_code(),
                    "body": error.body(),
                });
                let _ = self
                    .audit
                    .mark_failed(
                        actor.shop_id,
                        ai_request.id,
                        &error.to_string(),
                        &error_payload,
                        None,
                    )
                    .await;
                Err(map_ai_service_error(error))
            }
        }
    }

    pub async fn suggest_for_session(
        &self,
        actor: &AuthenticatedActor,
    ) -> ApiResult<RecommendationOrchestrationResult> {
        let session_token = actor
            .session_token()
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| ApiError::validation("widget session token is required"))?;
        let request = SessionRecommendationRequest {
            shop_id: actor.shop_id.to_string(),
            session_token: session_token.to_owned(),
            customer_id: actor.customer_id().map(|value| value.to_string()),
            top_k: 3,
        };
        let request_payload =
            serde_json::to_value(&request).map_err(|error| ApiError::Internal(error.into()))?;
        let ai_request = self
            .audit
            .start_request(StartAiRequest {
                shop_id: actor.shop_id,
                conversation_id: None,
                message_id: None,
                customer_id: actor.customer_id(),
                requested_by_operator_id: actor.operator_id(),
                service_name: self.ai_clients.recommendation.name.to_owned(),
                request_type: "session_recommendations".to_owned(),
                model_name: None,
                idempotency_key: None,
                input_payload: request_payload,
            })
            .await?;

        match self.ai_clients.session_recommendations(&request).await {
            Ok(call) => {
                let ai_request = self
                    .audit
                    .mark_succeeded(
                        actor.shop_id,
                        ai_request.id,
                        &call.response_json,
                        None,
                        call.latency_ms,
                    )
                    .await?;
                Ok(RecommendationOrchestrationResult {
                    ai_request,
                    response: call.payload,
                })
            }
            Err(error) if should_fallback_session_recommendations(&error) => {
                let fallback_response = empty_session_recommendation_response(actor.shop_id);
                let error_payload = json!({
                    "service_name": error.service_name(),
                    "status_code": error.status_code(),
                    "body": error.body(),
                    "fallback": "empty_session_recommendations",
                });
                let ai_request = self
                    .audit
                    .mark_failed(
                        actor.shop_id,
                        ai_request.id,
                        &error.to_string(),
                        &error_payload,
                        None,
                    )
                    .await?;
                Ok(RecommendationOrchestrationResult {
                    ai_request,
                    response: fallback_response,
                })
            }
            Err(error) => {
                let error_payload = json!({
                    "service_name": error.service_name(),
                    "status_code": error.status_code(),
                    "body": error.body(),
                });
                let _ = self
                    .audit
                    .mark_failed(
                        actor.shop_id,
                        ai_request.id,
                        &error.to_string(),
                        &error_payload,
                        None,
                    )
                    .await;
                Err(map_ai_service_error(error))
            }
        }
    }
}

fn should_fallback_session_recommendations(error: &AiServiceError) -> bool {
    error.is_retryable() || matches!(error, AiServiceError::InvalidResponse { .. })
}

fn empty_session_recommendation_response(shop_id: Uuid) -> RecommendationResponse {
    RecommendationResponse {
        conversation_id: None,
        shop_id: shop_id.to_string(),
        primary_intent: "generic_product_discovery".to_owned(),
        intent_confidence: 0.0,
        query_text: String::new(),
        recommendations: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::{empty_session_recommendation_response, should_fallback_session_recommendations};
    use serde_json::json;
    use shared_ai_clients::{AiServiceError, RecommendationMessageInput};
    use uuid::Uuid;

    #[test]
    fn recommendation_request_messages_keep_payloads() {
        let message = RecommendationMessageInput {
            sender_type: "customer".to_owned(),
            message_type: "text".to_owned(),
            body_text: Some("I need a gift".to_owned()),
            payload: json!({"foo":"bar"}),
            metadata: json!({"source":"chat"}),
            sent_at: None,
        };

        assert_eq!(message.payload["foo"], "bar");
        assert_eq!(message.metadata["source"], "chat");
    }

    #[test]
    fn session_recommendations_fallback_on_dependency_errors() {
        assert!(should_fallback_session_recommendations(
            &AiServiceError::CircuitOpen {
                service_name: "recommendation-service".to_owned(),
            }
        ));
        assert!(should_fallback_session_recommendations(
            &AiServiceError::Transport {
                service_name: "recommendation-service".to_owned(),
                message: "connection refused".to_owned(),
            }
        ));
        assert!(should_fallback_session_recommendations(
            &AiServiceError::InvalidResponse {
                service_name: "recommendation-service".to_owned(),
                message: "malformed json".to_owned(),
            }
        ));
        assert!(should_fallback_session_recommendations(
            &AiServiceError::HttpStatus {
                service_name: "recommendation-service".to_owned(),
                status_code: 503,
                body: "upstream unavailable".to_owned(),
            }
        ));
    }

    #[test]
    fn session_recommendations_do_not_fallback_on_validation_errors() {
        assert!(!should_fallback_session_recommendations(
            &AiServiceError::HttpStatus {
                service_name: "recommendation-service".to_owned(),
                status_code: 400,
                body: "{\"detail\":\"bad request\"}".to_owned(),
            }
        ));
        assert!(!should_fallback_session_recommendations(
            &AiServiceError::Serialization {
                service_name: "recommendation-service".to_owned(),
                message: "cannot serialize request".to_owned(),
            }
        ));
    }

    #[test]
    fn empty_session_recommendation_response_matches_widget_contract() {
        let shop_id = Uuid::new_v4();
        let response = empty_session_recommendation_response(shop_id);

        assert_eq!(response.conversation_id, None);
        assert_eq!(response.shop_id, shop_id.to_string());
        assert_eq!(response.primary_intent, "generic_product_discovery");
        assert_eq!(response.intent_confidence, 0.0);
        assert!(response.query_text.is_empty());
        assert!(response.recommendations.is_empty());
    }
}
