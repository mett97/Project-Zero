use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnqueuedJob {
    pub job_id: Uuid,
    pub queue_name: String,
    pub job_type: String,
    pub correlation_id: String,
    pub enqueued_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackgroundJobEnvelope {
    pub job_id: Uuid,
    pub correlation_id: String,
    pub request_id: Option<String>,
    pub idempotency_key: Option<String>,
    pub attempt: u32,
    pub max_attempts: u32,
    pub timeout_ms: u64,
    pub enqueued_at: DateTime<Utc>,
    pub not_before: Option<DateTime<Utc>>,
    #[serde(flatten)]
    pub payload: BackgroundJob,
}

impl BackgroundJobEnvelope {
    pub fn new(payload: BackgroundJob) -> Self {
        Self {
            job_id: Uuid::new_v4(),
            correlation_id: payload.default_correlation_id(),
            request_id: None,
            idempotency_key: payload.default_idempotency_key(),
            attempt: 0,
            max_attempts: payload.default_max_attempts(),
            timeout_ms: payload.default_timeout_ms(),
            enqueued_at: Utc::now(),
            not_before: None,
            payload,
        }
    }

    pub fn with_request_id(mut self, request_id: impl Into<String>) -> Self {
        self.request_id = Some(request_id.into());
        self
    }

    pub fn schedule_at(mut self, not_before: DateTime<Utc>) -> Self {
        self.not_before = Some(not_before);
        self
    }

    pub fn retry_at(&self, not_before: DateTime<Utc>) -> Self {
        let mut next = self.clone();
        next.attempt += 1;
        next.enqueued_at = Utc::now();
        next.not_before = Some(not_before);
        next
    }

    pub fn job_type(&self) -> &'static str {
        self.payload.job_type()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "job_type", rename_all = "snake_case")]
pub enum BackgroundJob {
    WebhookProcessing {
        shop_id: Uuid,
        shop_domain: String,
        webhook_event_id: Uuid,
        topic: String,
        webhook_id: Option<String>,
    },
    FullCatalogSync {
        shop_id: Uuid,
    },
    IncrementalProductSync {
        shop_id: Uuid,
        product_reference: String,
        reason: Option<String>,
    },
    CustomerSync {
        shop_id: Uuid,
        customer_reference: Option<String>,
        reason: Option<String>,
    },
    AttachmentProcessing {
        shop_id: Uuid,
        conversation_id: Uuid,
        message_id: Uuid,
        attachment_id: Uuid,
        storage_bucket: String,
        storage_path: String,
        mime_type: String,
    },
    EmbeddingGenerationRequest {
        shop_id: Uuid,
        product_id: Uuid,
        source_text: String,
        model_name: Option<String>,
    },
    VectorReindex {
        shop_id: Uuid,
        product_reference: Option<String>,
    },
    AiSuggestionRefresh {
        shop_id: Uuid,
        conversation_id: Uuid,
        message_id: Option<Uuid>,
        customer_id: Option<Uuid>,
    },
    CacheInvalidation {
        shop_id: Uuid,
        scope: CacheInvalidationScope,
    },
    CleanupJob {
        shop_id: Option<Uuid>,
        scope: CleanupScope,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CacheInvalidationScope {
    ShopConfig,
    ProductCatalog,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CleanupScope {
    DeadLetter,
    Idempotency,
}

impl BackgroundJob {
    pub fn job_type(&self) -> &'static str {
        match self {
            Self::WebhookProcessing { .. } => "webhook_processing",
            Self::FullCatalogSync { .. } => "full_catalog_sync",
            Self::IncrementalProductSync { .. } => "incremental_product_sync",
            Self::CustomerSync { .. } => "customer_sync",
            Self::AttachmentProcessing { .. } => "attachment_processing",
            Self::EmbeddingGenerationRequest { .. } => "embedding_generation_request",
            Self::VectorReindex { .. } => "vector_reindex",
            Self::AiSuggestionRefresh { .. } => "ai_suggestion_refresh",
            Self::CacheInvalidation { .. } => "cache_invalidation",
            Self::CleanupJob { .. } => "cleanup_job",
        }
    }

    pub fn default_max_attempts(&self) -> u32 {
        match self {
            Self::CleanupJob { .. } => 2,
            Self::CacheInvalidation { .. } => 3,
            Self::WebhookProcessing { .. }
            | Self::FullCatalogSync { .. }
            | Self::IncrementalProductSync { .. }
            | Self::CustomerSync { .. }
            | Self::AttachmentProcessing { .. }
            | Self::EmbeddingGenerationRequest { .. }
            | Self::VectorReindex { .. }
            | Self::AiSuggestionRefresh { .. } => 5,
        }
    }

    pub fn default_timeout_ms(&self) -> u64 {
        match self {
            Self::CleanupJob { .. } | Self::CacheInvalidation { .. } => 10_000,
            Self::WebhookProcessing { .. } => 30_000,
            Self::AttachmentProcessing { .. } => 45_000,
            Self::EmbeddingGenerationRequest { .. } => 60_000,
            Self::AiSuggestionRefresh { .. } => 60_000,
            Self::CustomerSync {
                customer_reference, ..
            } => {
                if customer_reference.is_some() {
                    60_000
                } else {
                    300_000
                }
            }
            Self::IncrementalProductSync { .. }
            | Self::VectorReindex {
                product_reference: Some(_),
                ..
            } => 90_000,
            Self::FullCatalogSync { .. }
            | Self::VectorReindex {
                product_reference: None,
                ..
            } => 900_000,
        }
    }

    pub fn default_idempotency_key(&self) -> Option<String> {
        match self {
            Self::WebhookProcessing {
                webhook_event_id, ..
            } => Some(format!("webhook-processing:{webhook_event_id}")),
            Self::FullCatalogSync { shop_id } => Some(format!("full-catalog-sync:{shop_id}")),
            Self::IncrementalProductSync {
                shop_id,
                product_reference,
                ..
            } => Some(format!(
                "incremental-product-sync:{shop_id}:{product_reference}"
            )),
            Self::CustomerSync {
                shop_id,
                customer_reference,
                ..
            } => Some(match customer_reference {
                Some(customer_reference) => {
                    format!("customer-sync:{shop_id}:{customer_reference}")
                }
                None => format!("customer-sync:{shop_id}:full"),
            }),
            Self::AttachmentProcessing { attachment_id, .. } => {
                Some(format!("attachment-processing:{attachment_id}"))
            }
            Self::EmbeddingGenerationRequest {
                shop_id,
                product_id,
                ..
            } => Some(format!("embedding-generation:{shop_id}:{product_id}")),
            Self::VectorReindex {
                shop_id,
                product_reference,
            } => Some(match product_reference {
                Some(product_reference) => format!("vector-reindex:{shop_id}:{product_reference}"),
                None => format!("vector-reindex:{shop_id}:full"),
            }),
            Self::AiSuggestionRefresh {
                shop_id,
                conversation_id,
                message_id,
                ..
            } => Some(match message_id {
                Some(message_id) => {
                    format!("ai-suggestion-refresh:{shop_id}:{conversation_id}:{message_id}")
                }
                None => format!("ai-suggestion-refresh:{shop_id}:{conversation_id}"),
            }),
            Self::CacheInvalidation { shop_id, scope } => {
                Some(format!("cache-invalidation:{shop_id}:{scope:?}"))
            }
            Self::CleanupJob { shop_id, scope } => Some(format!(
                "cleanup-job:{}:{scope:?}",
                shop_id
                    .map(|shop_id| shop_id.to_string())
                    .unwrap_or_else(|| "global".to_owned())
            )),
        }
    }

    pub fn default_correlation_id(&self) -> String {
        match self {
            Self::WebhookProcessing {
                webhook_event_id, ..
            } => webhook_event_id.to_string(),
            Self::FullCatalogSync { shop_id }
            | Self::CustomerSync { shop_id, .. }
            | Self::CacheInvalidation { shop_id, .. } => shop_id.to_string(),
            Self::IncrementalProductSync {
                shop_id,
                product_reference,
                ..
            } => format!("{shop_id}:{product_reference}"),
            Self::AttachmentProcessing {
                conversation_id,
                message_id,
                ..
            } => format!("{conversation_id}:{message_id}"),
            Self::EmbeddingGenerationRequest { product_id, .. } => product_id.to_string(),
            Self::VectorReindex {
                shop_id,
                product_reference,
            } => product_reference
                .clone()
                .map(|product_reference| format!("{shop_id}:{product_reference}"))
                .unwrap_or_else(|| format!("{shop_id}:full")),
            Self::AiSuggestionRefresh {
                conversation_id,
                message_id,
                ..
            } => message_id
                .map(|message_id| format!("{conversation_id}:{message_id}"))
                .unwrap_or_else(|| conversation_id.to_string()),
            Self::CleanupJob { shop_id, .. } => shop_id
                .map(|shop_id| shop_id.to_string())
                .unwrap_or_else(|| "global-cleanup".to_owned()),
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use uuid::Uuid;

    use super::{BackgroundJob, BackgroundJobEnvelope, CleanupScope};

    #[test]
    fn background_job_envelope_round_trips() {
        let envelope = BackgroundJobEnvelope::new(BackgroundJob::FullCatalogSync {
            shop_id: Uuid::new_v4(),
        })
        .with_request_id("req-123");

        let serialized = serde_json::to_string(&envelope).expect("serialize");
        let deserialized: BackgroundJobEnvelope =
            serde_json::from_str(&serialized).expect("deserialize");

        assert_eq!(deserialized.request_id.as_deref(), Some("req-123"));
        assert_eq!(deserialized.job_type(), "full_catalog_sync");
    }

    #[test]
    fn retry_increments_attempt_and_sets_schedule() {
        let envelope = BackgroundJobEnvelope::new(BackgroundJob::CleanupJob {
            shop_id: None,
            scope: CleanupScope::DeadLetter,
        });
        let retried = envelope.retry_at(Utc::now());

        assert_eq!(retried.attempt, 1);
        assert!(retried.not_before.is_some());
    }
}
