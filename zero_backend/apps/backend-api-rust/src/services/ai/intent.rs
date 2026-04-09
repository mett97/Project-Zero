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
use shared_ai_clients::{AiServiceClients, IntentAnalysisRequest, IntentAnalysisResponse};
use shared_domain::AiRequest;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct IntentOrchestrationResult {
    pub ai_request: AiRequest,
    pub response: IntentAnalysisResponse,
}

#[derive(Clone)]
pub struct IntentOrchestrationService {
    audit: AiAuditService,
    ai_clients: AiServiceClients,
    conversations: ConversationRepository,
    messages: MessageRepository,
}

impl IntentOrchestrationService {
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

    pub async fn analyze_conversation(
        &self,
        actor: &AuthenticatedActor,
        conversation_id: Uuid,
    ) -> ApiResult<IntentOrchestrationResult> {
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
        let request = IntentAnalysisRequest {
            conversation_id: Some(conversation.id.to_string()),
            shop_id: Some(conversation.shop_id.to_string()),
            customer_id: conversation.customer_id.map(|value| value.to_string()),
            message_id: messages.last().map(|message| message.id.to_string()),
            message: None,
            messages: vec![],
            locale: None,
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
                service_name: self.ai_clients.intent.name.to_owned(),
                request_type: "intent_analysis".to_owned(),
                model_name: None,
                idempotency_key: None,
                input_payload: request_payload,
            })
            .await?;

        match self.ai_clients.analyze_intent(&request).await {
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
                Ok(IntentOrchestrationResult {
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
}
