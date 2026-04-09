use anyhow::{anyhow, Result};
use backend_api_rust::{
    error::ApiError,
    repositories::NewAiRequestRecord,
    services::sync_jobs::{
        BackgroundJob, BackgroundJobEnvelope, CacheInvalidationScope, CleanupScope,
    },
};
use chrono::Utc;
use serde_json::{json, Value};
use shared_ai_clients::{
    AiServiceError, DocumentExtractionRequest, DocumentSource, DocumentStorageSource,
    IntentAnalysisRequest, RecommendationRequest, SemanticSearchFilters, SemanticSearchRequest,
    WorkerEmbeddingRequest,
};
use shared_domain::{AiRequestStatus, WebhookStatus};
use shared_redis::dead_letter_queue_key;
use shared_shopify::WebhookTopic;

use crate::context::WorkerContext;

#[derive(Debug)]
pub enum ProcessError {
    Retryable(anyhow::Error),
    Fatal(anyhow::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobCompletion {
    Completed,
    Skipped,
}

pub async fn dispatch_job(
    context: &WorkerContext,
    queue_name: &str,
    envelope: &BackgroundJobEnvelope,
) -> Result<JobCompletion, ProcessError> {
    match &envelope.payload {
        BackgroundJob::WebhookProcessing {
            shop_id,
            shop_domain,
            webhook_event_id,
            topic,
            ..
        } => {
            handle_webhook_processing(context, *shop_id, shop_domain, *webhook_event_id, topic)
                .await
        }
        BackgroundJob::FullCatalogSync { shop_id } => {
            context
                .services
                .product_sync
                .sync_full(*shop_id)
                .await
                .map_err(map_api_error)?;

            Ok(JobCompletion::Completed)
        }
        BackgroundJob::IncrementalProductSync {
            shop_id,
            product_reference,
            ..
        } => {
            context
                .services
                .product_sync
                .sync_single_reference(*shop_id, product_reference)
                .await
                .map_err(map_api_error)?;

            Ok(JobCompletion::Completed)
        }
        BackgroundJob::CustomerSync {
            shop_id,
            customer_reference,
            ..
        } => {
            if let Some(customer_reference) = customer_reference {
                context
                    .services
                    .customer_sync
                    .sync_single_reference(*shop_id, customer_reference)
                    .await
                    .map_err(map_api_error)?;
            } else {
                context
                    .services
                    .customer_sync
                    .sync_full(*shop_id)
                    .await
                    .map_err(map_api_error)?;
            }

            Ok(JobCompletion::Completed)
        }
        BackgroundJob::AttachmentProcessing {
            shop_id,
            conversation_id,
            message_id,
            attachment_id,
            storage_bucket,
            storage_path,
            mime_type,
        } => {
            handle_attachment_processing(
                context,
                *shop_id,
                *conversation_id,
                *message_id,
                *attachment_id,
                storage_bucket,
                storage_path,
                mime_type,
            )
            .await
        }
        BackgroundJob::EmbeddingGenerationRequest {
            shop_id,
            product_id,
            source_text,
            model_name,
        } => {
            handle_embedding_generation(
                context,
                *shop_id,
                *product_id,
                source_text,
                model_name.as_deref(),
            )
            .await
        }
        BackgroundJob::VectorReindex {
            shop_id,
            product_reference,
        } => {
            handle_vector_reindex(context, *shop_id, product_reference.as_deref(), queue_name).await
        }
        BackgroundJob::AiSuggestionRefresh {
            shop_id,
            conversation_id,
            message_id,
            customer_id,
        } => {
            handle_ai_suggestion_refresh(
                context,
                *shop_id,
                *conversation_id,
                *message_id,
                *customer_id,
            )
            .await
        }
        BackgroundJob::CacheInvalidation { shop_id, scope } => {
            handle_cache_invalidation(context, *shop_id, scope).await
        }
        BackgroundJob::CleanupJob { shop_id, scope } => {
            handle_cleanup_job(context, *shop_id, scope).await
        }
    }
}

#[cfg(test)]
fn dispatch_label(job: &BackgroundJob) -> &'static str {
    job.job_type()
}

pub fn compute_backoff_delay_ms(base_delay_ms: u64, max_delay_ms: u64, next_attempt: u32) -> u64 {
    let factor = 2_u64.saturating_pow(next_attempt.saturating_sub(1));
    base_delay_ms.saturating_mul(factor).min(max_delay_ms)
}

impl ProcessError {
    pub fn retryable(error: impl Into<anyhow::Error>) -> Self {
        Self::Retryable(error.into())
    }

    pub fn fatal(error: impl Into<anyhow::Error>) -> Self {
        Self::Fatal(error.into())
    }

    pub fn is_retryable(&self) -> bool {
        matches!(self, Self::Retryable(_))
    }

    pub fn message(&self) -> String {
        match self {
            Self::Retryable(error) | Self::Fatal(error) => error.to_string(),
        }
    }
}

async fn handle_webhook_processing(
    context: &WorkerContext,
    shop_id: uuid::Uuid,
    shop_domain: &str,
    webhook_event_id: uuid::Uuid,
    topic: &str,
) -> Result<JobCompletion, ProcessError> {
    let Some(event) = context
        .repositories
        .webhooks
        .find_by_id(shop_id, webhook_event_id)
        .await
        .map_err(ProcessError::retryable)?
    else {
        return Ok(JobCompletion::Skipped);
    };

    if matches!(
        event.status,
        WebhookStatus::Processed | WebhookStatus::Ignored
    ) {
        return Ok(JobCompletion::Skipped);
    }

    context
        .repositories
        .webhooks
        .mark_processing(shop_id, webhook_event_id)
        .await
        .map_err(ProcessError::retryable)?;

    let processing_result =
        process_webhook_topic(context, shop_id, shop_domain, topic, &event.payload).await;

    match processing_result {
        Ok(completion) => {
            context
                .repositories
                .webhooks
                .mark_processed(shop_id, webhook_event_id, Utc::now())
                .await
                .map_err(ProcessError::retryable)?;
            Ok(completion)
        }
        Err(error) => {
            let message = error.message();
            let _ = context
                .repositories
                .webhooks
                .mark_failed(shop_id, webhook_event_id, &message)
                .await;
            Err(error)
        }
    }
}

async fn process_webhook_topic(
    context: &WorkerContext,
    shop_id: uuid::Uuid,
    shop_domain: &str,
    topic: &str,
    payload: &Value,
) -> Result<JobCompletion, ProcessError> {
    match topic
        .parse::<WebhookTopic>()
        .map_err(|error| ProcessError::fatal(anyhow!("unsupported webhook topic: {error}")))?
    {
        WebhookTopic::AppUninstalled => {
            context
                .services
                .shops
                .mark_uninstalled(shop_domain, Utc::now())
                .await
                .map_err(map_api_error)?;
            Ok(JobCompletion::Completed)
        }
        WebhookTopic::ProductsCreate | WebhookTopic::ProductsUpdate => {
            let product_reference =
                extract_shopify_reference(payload, "Product").ok_or_else(|| {
                    ProcessError::fatal(anyhow!("product webhook payload missing product id"))
                })?;
            enqueue_follow_up_job(
                context,
                &context.config.shopify.sync_queue_name,
                BackgroundJob::IncrementalProductSync {
                    shop_id,
                    product_reference,
                    reason: Some(format!("webhook:{topic}")),
                },
            )
            .await?;
            Ok(JobCompletion::Completed)
        }
        WebhookTopic::ProductsDelete => {
            context
                .services
                .product_sync
                .archive_from_webhook_payload(shop_id, payload)
                .await
                .map_err(map_api_error)?;
            Ok(JobCompletion::Completed)
        }
        WebhookTopic::CustomersCreate | WebhookTopic::CustomersUpdate => {
            let customer_reference =
                extract_shopify_reference(payload, "Customer").ok_or_else(|| {
                    ProcessError::fatal(anyhow!("customer webhook payload missing customer id"))
                })?;
            enqueue_follow_up_job(
                context,
                &context.config.shopify.sync_queue_name,
                BackgroundJob::CustomerSync {
                    shop_id,
                    customer_reference: Some(customer_reference),
                    reason: Some(format!("webhook:{topic}")),
                },
            )
            .await?;
            Ok(JobCompletion::Completed)
        }
    }
}

async fn handle_attachment_processing(
    context: &WorkerContext,
    shop_id: uuid::Uuid,
    conversation_id: uuid::Uuid,
    message_id: uuid::Uuid,
    attachment_id: uuid::Uuid,
    storage_bucket: &str,
    storage_path: &str,
    mime_type: &str,
) -> Result<JobCompletion, ProcessError> {
    let Some(_attachment) = context
        .repositories
        .attachments
        .find_by_id(shop_id, attachment_id)
        .await
        .map_err(ProcessError::retryable)?
    else {
        return Err(ProcessError::fatal(anyhow!(
            "attachment `{attachment_id}` not found"
        )));
    };
    let customer_id = context
        .repositories
        .conversations
        .find_by_id(shop_id, conversation_id)
        .await
        .map_err(ProcessError::retryable)?
        .and_then(|conversation| conversation.customer_id);

    context
        .repositories
        .attachments
        .update_payload(
            shop_id,
            attachment_id,
            json!({
                "processing": {
                    "status": "processing",
                    "started_at": Utc::now(),
                }
            }),
        )
        .await
        .map_err(ProcessError::retryable)?;

    let document_request = DocumentExtractionRequest {
        document_id: Some(attachment_id.to_string()),
        source: Some(DocumentSource::Storage(DocumentStorageSource {
            source_type: "storage".to_owned(),
            bucket: Some(storage_bucket.to_owned()),
            path: storage_path.to_owned(),
            file_name: None,
            mime_type: Some(mime_type.to_owned()),
            local_file_path: None,
        })),
        file_name: None,
        mime_type: Some(mime_type.to_owned()),
        text_content: None,
        base64_content: None,
        encoding: None,
        bucket: Some(storage_bucket.to_owned()),
        path: Some(storage_path.to_owned()),
        local_file_path: None,
    };
    let call = match context.ai_clients.extract_document(&document_request).await {
        Ok(call) => call,
        Err(error) => {
            let _ = context
                .repositories
                .attachments
                .update_payload(
                    shop_id,
                    attachment_id,
                    json!({
                        "processing": {
                            "status": "failed",
                            "failed_at": Utc::now(),
                            "error": {
                                "service_name": error.service_name(),
                                "status_code": error.status_code(),
                                "body": error.body(),
                                "message": error.to_string(),
                            }
                        }
                    }),
                )
                .await;
            return Err(map_ai_service_error_to_process(error));
        }
    };

    context
        .repositories
        .attachments
        .update_payload(
            shop_id,
            attachment_id,
            json!({
                "processing": {
                    "status": "completed",
                    "completed_at": Utc::now(),
                    "latency_ms": call.latency_ms,
                    "response": call.response_json,
                }
            }),
        )
        .await
        .map_err(ProcessError::retryable)?;
    enqueue_follow_up_job(
        context,
        &context.config.shopify.sync_queue_name,
        BackgroundJob::AiSuggestionRefresh {
            shop_id,
            conversation_id,
            message_id: Some(message_id),
            customer_id,
        },
    )
    .await?;

    Ok(JobCompletion::Completed)
}

async fn handle_embedding_generation(
    context: &WorkerContext,
    shop_id: uuid::Uuid,
    product_id: uuid::Uuid,
    source_text: &str,
    model_name: Option<&str>,
) -> Result<JobCompletion, ProcessError> {
    let request = WorkerEmbeddingRequest {
        shop_id: shop_id.to_string(),
        product_id: product_id.to_string(),
        source_text: source_text.to_owned(),
        model_name: model_name.map(str::to_owned),
    };
    let request_payload = serde_json::to_value(&request)
        .map_err(|error| ProcessError::fatal(anyhow!("invalid embeddings request: {error}")))?;

    let call = context
        .ai_clients
        .generate_embedding(&request)
        .await
        .map_err(map_ai_service_error_to_process)?;

    if call.payload.embedding.is_empty() {
        record_ai_request(
            context,
            NewAiRequestRecord {
                shop_id,
                conversation_id: None,
                message_id: None,
                customer_id: None,
                requested_by_operator_id: None,
                service_name: context.ai_clients.embeddings.name.to_owned(),
                request_type: "embedding_generation".to_owned(),
                status: AiRequestStatus::Failed,
                model_name: model_name.map(str::to_owned),
                idempotency_key: Some(format!("embedding-generation:{shop_id}:{product_id}")),
                input_payload: request_payload,
                output_payload: json!({}),
                error_payload: json!({ "message": "empty embedding returned" }),
                error_message: Some("empty embedding returned".to_owned()),
                latency_ms: Some(call.latency_ms),
                completed_at: Some(Utc::now()),
            },
        )
        .await;

        return Err(ProcessError::fatal(anyhow!(
            "embeddings-service returned an empty embedding"
        )));
    }

    context
        .repositories
        .products
        .upsert_embedding(
            shop_id,
            product_id,
            source_text,
            Some(&call.payload.model_name),
            &call.payload.embedding,
        )
        .await
        .map_err(ProcessError::retryable)?;

    record_ai_request(
        context,
        NewAiRequestRecord {
            shop_id,
            conversation_id: None,
            message_id: None,
            customer_id: None,
            requested_by_operator_id: None,
            service_name: context.ai_clients.embeddings.name.to_owned(),
            request_type: "embedding_generation".to_owned(),
            status: AiRequestStatus::Succeeded,
            model_name: Some(call.payload.model_name.clone()),
            idempotency_key: Some(format!("embedding-generation:{shop_id}:{product_id}")),
            input_payload: request_payload,
            output_payload: call.response_json,
            error_payload: json!({}),
            error_message: None,
            latency_ms: Some(call.latency_ms),
            completed_at: Some(Utc::now()),
        },
    )
    .await;

    Ok(JobCompletion::Completed)
}

async fn handle_vector_reindex(
    context: &WorkerContext,
    shop_id: uuid::Uuid,
    product_reference: Option<&str>,
    queue_name: &str,
) -> Result<JobCompletion, ProcessError> {
    let candidates = context
        .repositories
        .products
        .list_embedding_candidates(shop_id, product_reference)
        .await
        .map_err(ProcessError::retryable)?;

    for candidate in candidates {
        context
            .services
            .product_sync
            .reindex(shop_id, candidate.product_id)
            .await
            .map_err(map_api_error)?;

        enqueue_follow_up_job(
            context,
            queue_name,
            BackgroundJob::EmbeddingGenerationRequest {
                shop_id,
                product_id: candidate.product_id,
                source_text: candidate.source_text,
                model_name: None,
            },
        )
        .await?;
    }

    Ok(JobCompletion::Completed)
}

async fn handle_ai_suggestion_refresh(
    context: &WorkerContext,
    shop_id: uuid::Uuid,
    conversation_id: uuid::Uuid,
    message_id: Option<uuid::Uuid>,
    customer_id: Option<uuid::Uuid>,
) -> Result<JobCompletion, ProcessError> {
    let intent_request = IntentAnalysisRequest {
        conversation_id: Some(conversation_id.to_string()),
        shop_id: Some(shop_id.to_string()),
        customer_id: customer_id.map(|value| value.to_string()),
        message_id: message_id.map(|value| value.to_string()),
        message: None,
        messages: vec![],
        locale: None,
    };
    let intent_request_payload = serde_json::to_value(&intent_request)
        .map_err(|error| ProcessError::fatal(anyhow!("invalid intent request: {error}")))?;
    match context.ai_clients.analyze_intent(&intent_request).await {
        Ok(call) => {
            record_ai_request(
                context,
                NewAiRequestRecord {
                    shop_id,
                    conversation_id: Some(conversation_id),
                    message_id,
                    customer_id,
                    requested_by_operator_id: None,
                    service_name: context.ai_clients.intent.name.to_owned(),
                    request_type: "intent_prediction".to_owned(),
                    status: AiRequestStatus::Succeeded,
                    model_name: None,
                    idempotency_key: Some(format!(
                        "intent_prediction:{shop_id}:{conversation_id}:{}",
                        message_id
                            .map(|value| value.to_string())
                            .unwrap_or_else(|| "none".to_owned())
                    )),
                    input_payload: intent_request_payload,
                    output_payload: call.response_json,
                    error_payload: json!({}),
                    error_message: None,
                    latency_ms: Some(call.latency_ms),
                    completed_at: Some(Utc::now()),
                },
            )
            .await;
        }
        Err(error) => {
            record_ai_request(
                context,
                NewAiRequestRecord {
                    shop_id,
                    conversation_id: Some(conversation_id),
                    message_id,
                    customer_id,
                    requested_by_operator_id: None,
                    service_name: context.ai_clients.intent.name.to_owned(),
                    request_type: "intent_prediction".to_owned(),
                    status: AiRequestStatus::Failed,
                    model_name: None,
                    idempotency_key: Some(format!(
                        "intent_prediction:{shop_id}:{conversation_id}:{}",
                        message_id
                            .map(|value| value.to_string())
                            .unwrap_or_else(|| "none".to_owned())
                    )),
                    input_payload: intent_request_payload,
                    output_payload: json!({}),
                    error_payload: json!({
                        "service_name": error.service_name(),
                        "status_code": error.status_code(),
                        "body": error.body(),
                    }),
                    error_message: Some(error.to_string()),
                    latency_ms: None,
                    completed_at: Some(Utc::now()),
                },
            )
            .await;
            return Err(map_ai_service_error_to_process(error));
        }
    }

    let semantic_request = SemanticSearchRequest {
        shop_id: shop_id.to_string(),
        query_text: None,
        conversation_id: Some(conversation_id.to_string()),
        message_id: message_id.map(|value| value.to_string()),
        customer_id: customer_id.map(|value| value.to_string()),
        top_k: Some(10),
        filters: SemanticSearchFilters::default(),
    };
    let semantic_request_payload = serde_json::to_value(&semantic_request).map_err(|error| {
        ProcessError::fatal(anyhow!("invalid semantic search request: {error}"))
    })?;
    match context
        .ai_clients
        .semantic_search_products(&semantic_request)
        .await
    {
        Ok(call) => {
            record_ai_request(
                context,
                NewAiRequestRecord {
                    shop_id,
                    conversation_id: Some(conversation_id),
                    message_id,
                    customer_id,
                    requested_by_operator_id: None,
                    service_name: context.ai_clients.semantic_search.name.to_owned(),
                    request_type: "semantic_search".to_owned(),
                    status: AiRequestStatus::Succeeded,
                    model_name: None,
                    idempotency_key: Some(format!(
                        "semantic_search:{shop_id}:{conversation_id}:{}",
                        message_id
                            .map(|value| value.to_string())
                            .unwrap_or_else(|| "none".to_owned())
                    )),
                    input_payload: semantic_request_payload,
                    output_payload: call.response_json,
                    error_payload: json!({}),
                    error_message: None,
                    latency_ms: Some(call.latency_ms),
                    completed_at: Some(Utc::now()),
                },
            )
            .await;
        }
        Err(error) => {
            record_ai_request(
                context,
                NewAiRequestRecord {
                    shop_id,
                    conversation_id: Some(conversation_id),
                    message_id,
                    customer_id,
                    requested_by_operator_id: None,
                    service_name: context.ai_clients.semantic_search.name.to_owned(),
                    request_type: "semantic_search".to_owned(),
                    status: AiRequestStatus::Failed,
                    model_name: None,
                    idempotency_key: Some(format!(
                        "semantic_search:{shop_id}:{conversation_id}:{}",
                        message_id
                            .map(|value| value.to_string())
                            .unwrap_or_else(|| "none".to_owned())
                    )),
                    input_payload: semantic_request_payload,
                    output_payload: json!({}),
                    error_payload: json!({
                        "service_name": error.service_name(),
                        "status_code": error.status_code(),
                        "body": error.body(),
                    }),
                    error_message: Some(error.to_string()),
                    latency_ms: None,
                    completed_at: Some(Utc::now()),
                },
            )
            .await;
            return Err(map_ai_service_error_to_process(error));
        }
    }

    let recommendation_request = RecommendationRequest {
        conversation_id: Some(conversation_id.to_string()),
        shop_id: Some(shop_id.to_string()),
        customer_id: customer_id.map(|value| value.to_string()),
        messages: vec![],
        customer_context: None,
        shop_context: None,
        candidate_products: vec![],
        product_ids: vec![],
        top_k: 3,
    };
    let recommendation_request_payload = serde_json::to_value(&recommendation_request)
        .map_err(|error| ProcessError::fatal(anyhow!("invalid recommendation request: {error}")))?;
    match context
        .ai_clients
        .top_3_recommendations(&recommendation_request)
        .await
    {
        Ok(call) => {
            record_ai_request(
                context,
                NewAiRequestRecord {
                    shop_id,
                    conversation_id: Some(conversation_id),
                    message_id,
                    customer_id,
                    requested_by_operator_id: None,
                    service_name: context.ai_clients.recommendation.name.to_owned(),
                    request_type: "top_3_recommendations".to_owned(),
                    status: AiRequestStatus::Succeeded,
                    model_name: None,
                    idempotency_key: Some(format!(
                        "top_3_recommendations:{shop_id}:{conversation_id}:{}",
                        message_id
                            .map(|value| value.to_string())
                            .unwrap_or_else(|| "none".to_owned())
                    )),
                    input_payload: recommendation_request_payload,
                    output_payload: call.response_json,
                    error_payload: json!({}),
                    error_message: None,
                    latency_ms: Some(call.latency_ms),
                    completed_at: Some(Utc::now()),
                },
            )
            .await;
        }
        Err(error) => {
            record_ai_request(
                context,
                NewAiRequestRecord {
                    shop_id,
                    conversation_id: Some(conversation_id),
                    message_id,
                    customer_id,
                    requested_by_operator_id: None,
                    service_name: context.ai_clients.recommendation.name.to_owned(),
                    request_type: "top_3_recommendations".to_owned(),
                    status: AiRequestStatus::Failed,
                    model_name: None,
                    idempotency_key: Some(format!(
                        "top_3_recommendations:{shop_id}:{conversation_id}:{}",
                        message_id
                            .map(|value| value.to_string())
                            .unwrap_or_else(|| "none".to_owned())
                    )),
                    input_payload: recommendation_request_payload,
                    output_payload: json!({}),
                    error_payload: json!({
                        "service_name": error.service_name(),
                        "status_code": error.status_code(),
                        "body": error.body(),
                    }),
                    error_message: Some(error.to_string()),
                    latency_ms: None,
                    completed_at: Some(Utc::now()),
                },
            )
            .await;
            return Err(map_ai_service_error_to_process(error));
        }
    }

    Ok(JobCompletion::Completed)
}

async fn handle_cache_invalidation(
    context: &WorkerContext,
    shop_id: uuid::Uuid,
    scope: &CacheInvalidationScope,
) -> Result<JobCompletion, ProcessError> {
    match scope {
        CacheInvalidationScope::ShopConfig => {
            let shop = context
                .services
                .shops
                .get_by_id(shop_id)
                .await
                .map_err(map_api_error)?;
            context
                .cache
                .invalidate_shop(shop.id, &shop.shop_domain)
                .await
                .map_err(ProcessError::retryable)?;
        }
        CacheInvalidationScope::ProductCatalog => {
            context
                .cache
                .bump_product_catalog_version(shop_id)
                .await
                .map_err(ProcessError::retryable)?;
        }
    }

    Ok(JobCompletion::Completed)
}

async fn handle_cleanup_job(
    context: &WorkerContext,
    _shop_id: Option<uuid::Uuid>,
    scope: &CleanupScope,
) -> Result<JobCompletion, ProcessError> {
    match scope {
        CleanupScope::DeadLetter => {
            for queue_name in &context.config.queue_names {
                context
                    .redis
                    .trim_list(
                        &dead_letter_queue_key(queue_name),
                        context.config.dead_letter_max_entries,
                    )
                    .await
                    .map_err(ProcessError::retryable)?;
            }
        }
        CleanupScope::Idempotency => {
            tracing::debug!("idempotency cleanup skipped because Redis TTL handles expiry");
        }
    }

    Ok(JobCompletion::Completed)
}

async fn enqueue_follow_up_job(
    context: &WorkerContext,
    queue_name: &str,
    job: BackgroundJob,
) -> Result<(), ProcessError> {
    let envelope = BackgroundJobEnvelope::new(job);
    context
        .redis
        .enqueue_json(queue_name, &envelope)
        .await
        .map_err(ProcessError::retryable)
}

async fn record_ai_request(context: &WorkerContext, record: NewAiRequestRecord) {
    let _ = context.repositories.ai_requests.create(&record).await;
}

fn map_api_error(error: ApiError) -> ProcessError {
    match error {
        ApiError::DependencyUnavailable(message) => {
            if is_fatal_dependency_unavailable(&message) {
                ProcessError::fatal(anyhow!(message))
            } else {
                ProcessError::retryable(anyhow!(message))
            }
        }
        ApiError::Internal(_) | ApiError::TooManyRequests(_) => {
            ProcessError::retryable(anyhow!(error.to_string()))
        }
        ApiError::Validation { .. }
        | ApiError::Unauthorized(_)
        | ApiError::Forbidden(_)
        | ApiError::NotFound(_)
        | ApiError::Conflict(_) => ProcessError::fatal(anyhow!(error.to_string())),
    }
}

fn is_fatal_dependency_unavailable(message: &str) -> bool {
    let normalized = message.to_ascii_lowercase();

    normalized.contains("status 401")
        || normalized.contains("invalid api key or access token")
        || normalized.contains("exceeds the single query max cost limit")
        || normalized.contains("doesn't exist on type")
        || normalized.contains("cannot query field")
        || normalized.contains("not approved to use the")
        || normalized.contains("protected-customer-data")
}

fn map_ai_service_error_to_process(error: AiServiceError) -> ProcessError {
    if error.is_retryable() {
        ProcessError::retryable(anyhow!(error.to_string()))
    } else {
        ProcessError::fatal(anyhow!(error.to_string()))
    }
}

fn extract_shopify_reference(payload: &Value, resource: &str) -> Option<String> {
    if let Some(gid) = payload.get("admin_graphql_api_id").and_then(Value::as_str) {
        return Some(gid.to_owned());
    }

    payload.get("id").and_then(|value| match value {
        Value::Number(number) => number
            .as_i64()
            .map(|id| format!("gid://shopify/{resource}/{id}")),
        Value::String(value) => Some(if value.starts_with("gid://shopify/") {
            value.clone()
        } else if value.chars().all(|character| character.is_ascii_digit()) {
            format!("gid://shopify/{resource}/{value}")
        } else {
            value.clone()
        }),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::{compute_backoff_delay_ms, dispatch_label, is_fatal_dependency_unavailable};
    use backend_api_rust::services::sync_jobs::BackgroundJob;

    #[test]
    fn dispatcher_label_matches_job_type() {
        let job = BackgroundJob::FullCatalogSync {
            shop_id: uuid::Uuid::nil(),
        };

        assert_eq!(dispatch_label(&job), "full_catalog_sync");
    }

    #[test]
    fn retry_backoff_grows_and_caps() {
        assert_eq!(compute_backoff_delay_ms(1000, 30_000, 1), 1000);
        assert_eq!(compute_backoff_delay_ms(1000, 30_000, 2), 2000);
        assert_eq!(compute_backoff_delay_ms(1000, 30_000, 6), 30_000);
    }

    #[test]
    fn idempotency_keys_are_stable_for_incremental_jobs() {
        let job = BackgroundJob::IncrementalProductSync {
            shop_id: uuid::Uuid::nil(),
            product_reference: "gid://shopify/Product/1".to_owned(),
            reason: Some("webhook".to_owned()),
        };

        assert_eq!(
            job.default_idempotency_key().as_deref(),
            Some("incremental-product-sync:00000000-0000-0000-0000-000000000000:gid://shopify/Product/1")
        );
    }

    #[test]
    fn detects_fatal_shopify_auth_errors() {
        assert!(is_fatal_dependency_unavailable(
            "shopify request failed with status 401: invalid api key or access token"
        ));
    }

    #[test]
    fn detects_fatal_shopify_query_cost_errors() {
        assert!(is_fatal_dependency_unavailable(
            "shopify graphql returned errors: Query cost is 1409, which exceeds the single query max cost limit (1000)."
        ));
    }

    #[test]
    fn detects_fatal_shopify_schema_errors() {
        assert!(is_fatal_dependency_unavailable(
            "shopify graphql returned errors: Field 'acceptsMarketing' doesn't exist on type 'Customer'"
        ));
    }

    #[test]
    fn detects_fatal_shopify_protected_customer_data_errors() {
        assert!(is_fatal_dependency_unavailable(
            "shopify graphql returned errors: This app is not approved to use the firstName field. See https://shopify.dev/docs/apps/launch/protected-customer-data for more details."
        ));
    }

    #[test]
    fn keeps_transient_dependency_errors_retryable() {
        assert!(!is_fatal_dependency_unavailable(
            "shopify request failed with status 500: upstream timeout"
        ));
    }
}
