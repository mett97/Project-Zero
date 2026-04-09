use crate::{
    error::{ApiError, ApiResult},
    repositories::{NewWebhookEventRecord, WebhookRepository},
    services::{
        jobs::JobEnqueuer,
        sync_jobs::{BackgroundJob, BackgroundJobEnvelope},
        ShopService,
    },
};
use serde_json::{json, Value};
use shared_shopify::{verify_webhook_hmac, WebhookTopic};
use std::sync::Arc;
use tracing::warn;

#[derive(Debug, Clone)]
pub struct IncomingWebhookRequest {
    pub topic: WebhookTopic,
    pub topic_header: Option<String>,
    pub shop_domain: String,
    pub webhook_id: Option<String>,
    pub hmac: String,
    pub raw_body: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct WebhookAcknowledgement {
    pub duplicate: bool,
}

#[derive(Clone)]
pub struct WebhookService {
    api_secret: String,
    queue_name: String,
    shops: ShopService,
    repository: WebhookRepository,
    job_enqueuer: Arc<dyn JobEnqueuer>,
}

impl WebhookService {
    pub fn new(
        api_secret: String,
        queue_name: String,
        shops: ShopService,
        repository: WebhookRepository,
        job_enqueuer: Arc<dyn JobEnqueuer>,
    ) -> Self {
        Self {
            api_secret,
            queue_name,
            shops,
            repository,
            job_enqueuer,
        }
    }

    pub async fn handle_incoming(
        &self,
        request: IncomingWebhookRequest,
    ) -> ApiResult<WebhookAcknowledgement> {
        if let Some(topic_header) = &request.topic_header {
            let parsed_header_topic = topic_header
                .parse::<WebhookTopic>()
                .map_err(ApiError::validation)?;
            if parsed_header_topic != request.topic {
                return Err(ApiError::validation(
                    "webhook topic header does not match route topic",
                ));
            }
        }

        let valid = verify_webhook_hmac(&self.api_secret, &request.raw_body, &request.hmac)
            .map_err(|error| ApiError::Unauthorized(error.to_string()))?;
        if !valid {
            return Err(ApiError::Unauthorized(
                "invalid shopify webhook signature".to_owned(),
            ));
        }

        let shop = match self.shops.get_by_domain(&request.shop_domain).await {
            Ok(shop) => shop,
            Err(ApiError::NotFound(_)) if should_ack_missing_shop(request.topic) => {
                warn!(
                    shop_domain = %request.shop_domain,
                    topic = request.topic.as_path(),
                    "received Shopify uninstall webhook for unknown shop; acknowledging without persistence"
                );
                return Ok(WebhookAcknowledgement { duplicate: false });
            }
            Err(error) => return Err(error),
        };

        if let Some(webhook_id) = &request.webhook_id {
            if self
                .repository
                .find_by_delivery(shop.id, request.topic.as_path(), webhook_id)
                .await?
                .is_some()
            {
                return Ok(WebhookAcknowledgement { duplicate: true });
            }
        }

        let payload: Value = serde_json::from_slice(&request.raw_body)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&request.raw_body).into()));

        let event = self
            .repository
            .create(&NewWebhookEventRecord {
                shop_id: shop.id,
                topic: request.topic.as_path().to_owned(),
                webhook_id: request.webhook_id.clone(),
                headers: json!({
                    "x-shopify-shop-domain": request.shop_domain,
                    "x-shopify-topic": request.topic.as_path(),
                    "x-shopify-webhook-id": request.webhook_id,
                }),
                payload,
            })
            .await?;

        let envelope = BackgroundJobEnvelope::new(BackgroundJob::WebhookProcessing {
            shop_id: shop.id,
            shop_domain: shop.shop_domain,
            webhook_event_id: event.id,
            topic: event.topic,
            webhook_id: event.webhook_id,
        });

        self.job_enqueuer
            .enqueue(
                &self.queue_name,
                serde_json::to_value(&envelope)
                    .map_err(|error| ApiError::Internal(error.into()))?,
            )
            .await
            .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?;

        Ok(WebhookAcknowledgement { duplicate: false })
    }
}

fn should_ack_missing_shop(topic: WebhookTopic) -> bool {
    matches!(topic, WebhookTopic::AppUninstalled)
}

#[cfg(test)]
mod tests {
    use super::should_ack_missing_shop;
    use shared_shopify::WebhookTopic;

    #[test]
    fn acknowledges_missing_shop_for_uninstall_webhook() {
        assert!(should_ack_missing_shop(WebhookTopic::AppUninstalled));
    }

    #[test]
    fn keeps_missing_shop_as_error_for_other_topics() {
        assert!(!should_ack_missing_shop(WebhookTopic::ProductsUpdate));
        assert!(!should_ack_missing_shop(WebhookTopic::CustomersUpdate));
    }
}
