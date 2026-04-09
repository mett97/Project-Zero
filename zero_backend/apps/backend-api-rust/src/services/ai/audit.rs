use crate::{
    error::{ApiError, ApiResult},
    repositories::{AiRequestRepository, NewAiRequestRecord},
};
use serde_json::Value;
use shared_domain::{AiRequest, AiRequestStatus};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct StartAiRequest {
    pub shop_id: Uuid,
    pub conversation_id: Option<Uuid>,
    pub message_id: Option<Uuid>,
    pub customer_id: Option<Uuid>,
    pub requested_by_operator_id: Option<Uuid>,
    pub service_name: String,
    pub request_type: String,
    pub model_name: Option<String>,
    pub idempotency_key: Option<String>,
    pub input_payload: Value,
}

#[derive(Clone)]
pub struct AiAuditService {
    repository: AiRequestRepository,
}

impl AiAuditService {
    pub fn new(repository: AiRequestRepository) -> Self {
        Self { repository }
    }

    pub async fn start_request(&self, request: StartAiRequest) -> ApiResult<AiRequest> {
        let created = self
            .repository
            .create(&NewAiRequestRecord {
                shop_id: request.shop_id,
                conversation_id: request.conversation_id,
                message_id: request.message_id,
                customer_id: request.customer_id,
                requested_by_operator_id: request.requested_by_operator_id,
                service_name: request.service_name,
                request_type: request.request_type,
                status: AiRequestStatus::Queued,
                model_name: request.model_name,
                idempotency_key: request.idempotency_key,
                input_payload: request.input_payload,
                output_payload: serde_json::json!({}),
                error_payload: serde_json::json!({}),
                error_message: None,
                latency_ms: None,
                completed_at: None,
            })
            .await?;

        self.repository
            .mark_processing(created.shop_id, created.id)
            .await?
            .ok_or_else(|| ApiError::NotFound(format!("ai_request `{}` not found", created.id)))
    }

    pub async fn mark_succeeded(
        &self,
        shop_id: Uuid,
        ai_request_id: Uuid,
        output_payload: &Value,
        model_name: Option<&str>,
        latency_ms: i32,
    ) -> ApiResult<AiRequest> {
        self.repository
            .mark_succeeded(
                shop_id,
                ai_request_id,
                output_payload,
                model_name,
                Some(latency_ms),
            )
            .await?
            .ok_or_else(|| ApiError::NotFound(format!("ai_request `{ai_request_id}` not found")))
    }

    pub async fn mark_failed(
        &self,
        shop_id: Uuid,
        ai_request_id: Uuid,
        error_message: &str,
        error_payload: &Value,
        latency_ms: Option<i32>,
    ) -> ApiResult<AiRequest> {
        self.repository
            .mark_failed(
                shop_id,
                ai_request_id,
                error_message,
                error_payload,
                latency_ms,
            )
            .await?
            .ok_or_else(|| ApiError::NotFound(format!("ai_request `{ai_request_id}` not found")))
    }
}
