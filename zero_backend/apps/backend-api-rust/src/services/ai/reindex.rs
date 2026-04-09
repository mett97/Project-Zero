use crate::{
    error::{ApiError, ApiResult},
    guards::AuthenticatedActor,
    repositories::{AiRequestRepository, ProductRepository},
    services::ai::{
        audit::{AiAuditService, StartAiRequest},
        semantic::map_ai_service_error,
    },
};
use serde_json::json;
use shared_ai_clients::{AiServiceClients, WorkerEmbeddingRequest};
use shared_domain::AiRequest;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ProductReindexOrchestrationResult {
    pub ai_request: AiRequest,
    pub product_id: Uuid,
    pub model_name: String,
    pub embedding_dimension: usize,
    pub latency_ms: i32,
}

#[derive(Clone)]
pub struct ProductReindexOrchestrationService {
    audit: AiAuditService,
    ai_clients: AiServiceClients,
    products: ProductRepository,
}

impl ProductReindexOrchestrationService {
    pub fn new(
        repository: AiRequestRepository,
        ai_clients: AiServiceClients,
        products: ProductRepository,
    ) -> Self {
        Self {
            audit: AiAuditService::new(repository),
            ai_clients,
            products,
        }
    }

    pub async fn reindex_product(
        &self,
        actor: &AuthenticatedActor,
        product_id: Uuid,
    ) -> ApiResult<ProductReindexOrchestrationResult> {
        let requested_by_operator_id = actor.operator_id();
        let product = self
            .products
            .find_by_id(actor.shop_id, product_id)
            .await?
            .ok_or_else(|| ApiError::NotFound(format!("product `{product_id}` not found")))?;

        self.products
            .touch_reindex(actor.shop_id, product.id)
            .await?;

        let request = WorkerEmbeddingRequest {
            shop_id: actor.shop_id.to_string(),
            product_id: product.id.to_string(),
            source_text: product.source_text.clone(),
            model_name: None,
        };
        let request_payload =
            serde_json::to_value(&request).map_err(|error| ApiError::Internal(error.into()))?;
        let ai_request = self
            .audit
            .start_request(StartAiRequest {
                shop_id: actor.shop_id,
                conversation_id: None,
                message_id: None,
                customer_id: None,
                requested_by_operator_id,
                service_name: self.ai_clients.embeddings.name.to_owned(),
                request_type: "product_reindex".to_owned(),
                model_name: None,
                idempotency_key: Some(format!("product-reindex:{}:{}", actor.shop_id, product.id)),
                input_payload: request_payload,
            })
            .await?;

        match self.ai_clients.generate_embedding(&request).await {
            Ok(call) => {
                if call.payload.embedding.is_empty() {
                    let error_payload = json!({"message":"empty embedding returned"});
                    let _ = self
                        .audit
                        .mark_failed(
                            actor.shop_id,
                            ai_request.id,
                            "empty embedding returned",
                            &error_payload,
                            Some(call.latency_ms),
                        )
                        .await;
                    return Err(ApiError::DependencyUnavailable(
                        "embeddings-service returned an empty embedding".to_owned(),
                    ));
                }

                self.products
                    .upsert_embedding(
                        actor.shop_id,
                        product.id,
                        &product.source_text,
                        Some(&call.payload.model_name),
                        &call.payload.embedding,
                    )
                    .await?;

                let ai_request = self
                    .audit
                    .mark_succeeded(
                        actor.shop_id,
                        ai_request.id,
                        &call.response_json,
                        Some(&call.payload.model_name),
                        call.latency_ms,
                    )
                    .await?;

                Ok(ProductReindexOrchestrationResult {
                    ai_request,
                    product_id: product.id,
                    model_name: call.payload.model_name,
                    embedding_dimension: call.payload.embedding.len(),
                    latency_ms: call.latency_ms,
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
