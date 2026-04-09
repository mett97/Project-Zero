use crate::{
    error::{ApiError, ApiResult},
    repositories::AiRequestRepository,
    services::ai::audit::{AiAuditService, StartAiRequest},
};
use serde_json::json;
use shared_ai_clients::{
    AiServiceClients, AiServiceError, SemanticSearchRequest, SemanticSearchResponse,
};
use shared_domain::AiRequest;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct SemanticSearchOrchestrationResult {
    pub ai_request: AiRequest,
    pub response: SemanticSearchResponse,
}

#[derive(Clone)]
pub struct SemanticSearchOrchestrationService {
    audit: AiAuditService,
    ai_clients: AiServiceClients,
}

impl SemanticSearchOrchestrationService {
    pub fn new(repository: AiRequestRepository, ai_clients: AiServiceClients) -> Self {
        Self {
            audit: AiAuditService::new(repository),
            ai_clients,
        }
    }

    pub async fn search(
        &self,
        shop_id: Uuid,
        requested_by_operator_id: Option<Uuid>,
        request: SemanticSearchRequest,
    ) -> ApiResult<SemanticSearchOrchestrationResult> {
        let request_payload =
            serde_json::to_value(&request).map_err(|error| ApiError::Internal(error.into()))?;
        let ai_request = self
            .audit
            .start_request(StartAiRequest {
                shop_id,
                conversation_id: request
                    .conversation_id
                    .as_deref()
                    .and_then(|value| value.parse::<Uuid>().ok()),
                message_id: request
                    .message_id
                    .as_deref()
                    .and_then(|value| value.parse::<Uuid>().ok()),
                customer_id: request
                    .customer_id
                    .as_deref()
                    .and_then(|value| value.parse::<Uuid>().ok()),
                requested_by_operator_id,
                service_name: self.ai_clients.semantic_search.name.to_owned(),
                request_type: "semantic_search".to_owned(),
                model_name: None,
                idempotency_key: None,
                input_payload: request_payload,
            })
            .await?;

        match self.ai_clients.semantic_search_products(&request).await {
            Ok(call) => {
                let ai_request = self
                    .audit
                    .mark_succeeded(
                        shop_id,
                        ai_request.id,
                        &call.response_json,
                        None,
                        call.latency_ms,
                    )
                    .await?;
                Ok(SemanticSearchOrchestrationResult {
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
                        shop_id,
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

pub fn map_ai_service_error(error: AiServiceError) -> ApiError {
    match error {
        AiServiceError::HttpStatus {
            status_code,
            body,
            service_name,
        } if (400..500).contains(&status_code) && status_code != 429 => {
            ApiError::validation_with_details(
                format!("{service_name} rejected the request"),
                json!({
                    "status_code": status_code,
                    "body": body,
                }),
            )
        }
        other => ApiError::DependencyUnavailable(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::map_ai_service_error;
    use shared_ai_clients::AiServiceError;

    #[test]
    fn maps_client_side_ai_errors_to_validation() {
        let error = map_ai_service_error(AiServiceError::HttpStatus {
            service_name: "semantic-search-service".to_owned(),
            status_code: 400,
            body: "{\"detail\":\"bad query\"}".to_owned(),
        });

        assert_eq!(
            error.to_string(),
            "semantic-search-service rejected the request"
        );
    }
}
