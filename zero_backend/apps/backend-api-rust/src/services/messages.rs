use crate::{
    error::{ApiError, ApiResult},
    guards::AuthenticatedActor,
    repositories::{
        AttachmentRepository, ConversationRepository, CreateMessageRecord, MessageRepository,
        ProductCardSource, ProductRepository, ShopRepository,
    },
    services::{
        access::{actor_message_identity, authorize_conversation_access, require_operator},
        attachments::{AttachmentService, ResolvedAttachment},
        jobs::JobEnqueuer,
        sync_jobs::{BackgroundJob, BackgroundJobEnvelope},
    },
};
use serde_json::{json, Value};
use shared_domain::{Message, MessageType, SenderType};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ListMessagesParams {
    pub shop_id: Uuid,
    pub conversation_id: Uuid,
    pub limit: i64,
}

#[derive(Debug, Clone)]
pub struct CreateTextMessageCommand {
    pub conversation_id: Uuid,
    pub body_text: String,
    pub metadata: Value,
    pub client_message_id: Option<Uuid>,
}

#[derive(Debug, Clone)]
pub struct ProductPushCommand {
    pub conversation_id: Uuid,
    pub product_ids: Vec<Uuid>,
    pub body_text: Option<String>,
    pub metadata: Value,
    pub client_message_id: Option<Uuid>,
}

#[derive(Debug, Clone)]
pub struct MessageEnvelope {
    pub message: Message,
    pub attachments: Vec<ResolvedAttachment>,
}

#[derive(Clone)]
pub struct MessageService {
    conversation_repository: ConversationRepository,
    message_repository: MessageRepository,
    attachment_repository: AttachmentRepository,
    product_repository: ProductRepository,
    shop_repository: ShopRepository,
    attachment_service: AttachmentService,
    job_enqueuer: Arc<dyn JobEnqueuer>,
    sync_queue_name: String,
}

impl MessageService {
    pub fn new(
        conversation_repository: ConversationRepository,
        message_repository: MessageRepository,
        attachment_repository: AttachmentRepository,
        product_repository: ProductRepository,
        shop_repository: ShopRepository,
        attachment_service: AttachmentService,
        job_enqueuer: Arc<dyn JobEnqueuer>,
        sync_queue_name: String,
    ) -> Self {
        Self {
            conversation_repository,
            message_repository,
            attachment_repository,
            product_repository,
            shop_repository,
            attachment_service,
            job_enqueuer,
            sync_queue_name,
        }
    }

    pub async fn list_by_conversation(
        &self,
        actor: &AuthenticatedActor,
        params: ListMessagesParams,
    ) -> ApiResult<Vec<MessageEnvelope>> {
        let conversation = self
            .conversation_repository
            .find_by_id(actor.shop_id, params.conversation_id)
            .await?
            .ok_or_else(|| {
                ApiError::NotFound(format!(
                    "conversation `{}` not found",
                    params.conversation_id
                ))
            })?;
        authorize_conversation_access(actor, &conversation)?;

        let messages = self
            .message_repository
            .list_by_conversation(params.shop_id, params.conversation_id, params.limit)
            .await?;
        let message_ids = messages
            .iter()
            .map(|message| message.id)
            .collect::<Vec<_>>();
        let attachments = self
            .attachment_repository
            .list_by_message_ids(actor.shop_id, &message_ids)
            .await?;
        let resolved_attachments = self
            .attachment_service
            .resolve_attachments(attachments)
            .await?;

        Ok(messages
            .into_iter()
            .map(|message| MessageEnvelope {
                attachments: resolved_attachments
                    .iter()
                    .filter(|attachment| attachment.attachment.message_id == message.id)
                    .cloned()
                    .collect(),
                message,
            })
            .collect())
    }

    pub async fn create_text_message(
        &self,
        actor: &AuthenticatedActor,
        command: CreateTextMessageCommand,
    ) -> ApiResult<MessageEnvelope> {
        let body_text = trim_to_required(command.body_text)?;
        let conversation = self
            .load_accessible_conversation(actor, command.conversation_id)
            .await?;
        self.ensure_conversation_is_open(&conversation)?;
        let (sender_type, customer_id, operator_id) = actor_message_identity(actor)?;
        let record = CreateMessageRecord {
            id: None,
            shop_id: actor.shop_id,
            conversation_id: command.conversation_id,
            customer_id,
            operator_id,
            sender_type,
            message_type: MessageType::Text,
            body_text: Some(body_text),
            payload: json!({}),
            metadata: command.metadata,
            client_message_id: command.client_message_id,
        };

        let message = self.message_repository.create(&record).await?;
        self.enqueue_ai_refresh(
            actor.shop_id,
            conversation.id,
            Some(message.id),
            conversation.customer_id,
        )
        .await;

        Ok(MessageEnvelope {
            message,
            attachments: vec![],
        })
    }

    pub async fn create_product_push(
        &self,
        actor: &AuthenticatedActor,
        command: ProductPushCommand,
    ) -> ApiResult<MessageEnvelope> {
        require_operator(actor)?;
        let conversation = self
            .load_accessible_conversation(actor, command.conversation_id)
            .await?;
        self.ensure_conversation_is_open(&conversation)?;

        if command.product_ids.is_empty() {
            return Err(ApiError::validation("at least one product_id is required"));
        }

        let shop = self
            .shop_repository
            .find_by_id(actor.shop_id)
            .await?
            .ok_or_else(|| ApiError::NotFound(format!("shop `{}` not found", actor.shop_id)))?;
        let card_sources = self
            .product_repository
            .find_card_sources(actor.shop_id, &command.product_ids)
            .await?;

        if card_sources.len() != command.product_ids.len() {
            return Err(ApiError::NotFound(
                "one or more requested products were not found".to_owned(),
            ));
        }

        let product_cards = build_product_card_items(&shop.shop_domain, card_sources);

        let message = self
            .message_repository
            .create(&CreateMessageRecord {
                id: None,
                shop_id: actor.shop_id,
                conversation_id: command.conversation_id,
                customer_id: None,
                operator_id: actor.operator_id(),
                sender_type: SenderType::Operator,
                message_type: MessageType::ProductCards,
                body_text: trim_to_option(command.body_text),
                payload: json!({
                    "kind": "product_cards",
                    "items": product_cards,
                }),
                metadata: command.metadata,
                client_message_id: command.client_message_id,
            })
            .await?;

        Ok(MessageEnvelope {
            message,
            attachments: vec![],
        })
    }

    async fn load_accessible_conversation(
        &self,
        actor: &AuthenticatedActor,
        conversation_id: Uuid,
    ) -> ApiResult<shared_domain::Conversation> {
        let conversation = self
            .conversation_repository
            .find_by_id(actor.shop_id, conversation_id)
            .await?
            .ok_or_else(|| {
                ApiError::NotFound(format!("conversation `{conversation_id}` not found"))
            })?;
        authorize_conversation_access(actor, &conversation)?;
        Ok(conversation)
    }

    fn ensure_conversation_is_open(
        &self,
        conversation: &shared_domain::Conversation,
    ) -> ApiResult<()> {
        if conversation.status == shared_domain::ConversationStatus::Closed {
            return Err(ApiError::Conflict(
                "cannot create messages on a closed conversation".to_owned(),
            ));
        }

        Ok(())
    }

    async fn enqueue_ai_refresh(
        &self,
        shop_id: Uuid,
        conversation_id: Uuid,
        message_id: Option<Uuid>,
        customer_id: Option<Uuid>,
    ) {
        let envelope = BackgroundJobEnvelope::new(BackgroundJob::AiSuggestionRefresh {
            shop_id,
            conversation_id,
            message_id,
            customer_id,
        });

        let payload = match serde_json::to_value(&envelope) {
            Ok(payload) => payload,
            Err(error) => {
                tracing::error!(
                    conversation_id = %conversation_id,
                    error = %error,
                    "failed to serialize ai_suggestion_refresh job"
                );
                sentry::capture_message(
                    &format!(
                        "failed to serialize ai_suggestion_refresh for conversation {conversation_id}: {error}"
                    ),
                    sentry::Level::Warning,
                );
                return;
            }
        };

        if let Err(error) = self
            .job_enqueuer
            .enqueue(&self.sync_queue_name, payload)
            .await
        {
            tracing::error!(
                conversation_id = %conversation_id,
                error = %error,
                "failed to enqueue ai_suggestion_refresh job"
            );
            sentry::capture_message(
                &format!(
                    "failed to enqueue ai_suggestion_refresh for conversation {conversation_id}: {error}"
                ),
                sentry::Level::Warning,
            );
        }
    }
}

fn trim_to_required(value: String) -> ApiResult<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(ApiError::validation_with_details(
            "body_text is required for text messages",
            json!({ "field": "body_text" }),
        ));
    }

    Ok(trimmed.to_owned())
}

fn trim_to_option(value: Option<String>) -> Option<String> {
    value.and_then(|candidate| {
        let trimmed = candidate.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_owned())
    })
}

fn build_product_card_items(shop_domain: &str, card_sources: Vec<ProductCardSource>) -> Vec<Value> {
    card_sources
        .into_iter()
        .map(|source| {
            let view_product_url = source.online_store_url.clone().or_else(|| {
                source
                    .handle
                    .as_ref()
                    .map(|handle| format!("https://{shop_domain}/products/{handle}"))
            });
            let add_to_cart = source.shopify_variant_id.as_ref().map(|variant_id| {
                json!({
                    "shopify_variant_id": variant_id,
                    "variant_id": source.variant_id,
                    "quantity": 1,
                })
            });

            json!({
                "product_id": source.product_id,
                "shopify_product_id": source.shopify_product_id,
                "title": source.title,
                "vendor": source.vendor,
                "category": source.category,
                "available_for_sale": source.available_for_sale,
                "price": {
                    "min_amount": source.price_min_amount,
                    "max_amount": source.price_max_amount,
                    "currency_code": source.currency_code,
                },
                "image_url": source.image_url,
                "view_product_url": view_product_url,
                "variant": {
                    "id": source.variant_id,
                    "shopify_variant_id": source.shopify_variant_id,
                    "title": source.variant_title,
                    "price_amount": source.variant_price_amount,
                    "available_for_sale": source.variant_available_for_sale,
                },
                "add_to_cart": add_to_cart,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{build_product_card_items, trim_to_required};
    use crate::repositories::ProductCardSource;
    use uuid::Uuid;

    #[test]
    fn message_creation_requires_body() {
        let error = trim_to_required("   ".to_owned()).expect_err("must fail");
        assert_eq!(error.to_string(), "body_text is required for text messages");
    }

    #[test]
    fn product_push_builds_cards_payload() {
        let items = build_product_card_items(
            "demo-shop.myshopify.com",
            vec![ProductCardSource {
                product_id: Uuid::new_v4(),
                shopify_product_id: "gid://shopify/Product/1".to_owned(),
                handle: Some("demo-handle".to_owned()),
                title: "Demo".to_owned(),
                vendor: Some("Vendor".to_owned()),
                category: Some("Shoes".to_owned()),
                available_for_sale: true,
                price_min_amount: Some(10.0),
                price_max_amount: Some(12.0),
                currency_code: Some("EUR".to_owned()),
                image_url: Some("https://example.com/image.png".to_owned()),
                online_store_url: None,
                variant_id: Some(Uuid::new_v4()),
                shopify_variant_id: Some("gid://shopify/ProductVariant/1".to_owned()),
                variant_title: Some("42".to_owned()),
                variant_price_amount: Some(10.0),
                variant_available_for_sale: Some(true),
            }],
        );

        assert_eq!(items.len(), 1);
        assert_eq!(
            items[0]["view_product_url"].as_str(),
            Some("https://demo-shop.myshopify.com/products/demo-handle")
        );
        assert_eq!(
            items[0]["add_to_cart"]["shopify_variant_id"].as_str(),
            Some("gid://shopify/ProductVariant/1")
        );
    }
}
