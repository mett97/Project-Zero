use chrono::{DateTime, Utc};
use rocket::{form::FromForm, fs::TempFile};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::{
    error::ApiResult,
    models::common::normalize_limit,
    services::{
        attachments::ResolvedAttachment,
        messages::{
            CreateTextMessageCommand, ListMessagesParams, MessageEnvelope, ProductPushCommand,
        },
    },
};

#[derive(Debug, Clone, FromForm)]
pub struct MessageListQuery {
    pub limit: Option<i64>,
}

impl MessageListQuery {
    pub fn into_params(
        self,
        shop_id: Uuid,
        conversation_id: Uuid,
    ) -> ApiResult<ListMessagesParams> {
        Ok(ListMessagesParams {
            shop_id,
            conversation_id,
            limit: normalize_limit(self.limit)?,
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateTextMessageRequest {
    pub body_text: String,
    pub metadata: Option<Value>,
    pub client_message_id: Option<Uuid>,
}

impl CreateTextMessageRequest {
    pub fn into_command(self, conversation_id: Uuid) -> CreateTextMessageCommand {
        CreateTextMessageCommand {
            conversation_id,
            body_text: self.body_text,
            metadata: self.metadata.unwrap_or(Value::Object(Default::default())),
            client_message_id: self.client_message_id,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProductPushRequest {
    pub product_ids: Vec<Uuid>,
    pub body_text: Option<String>,
    pub metadata: Option<Value>,
    pub client_message_id: Option<Uuid>,
}

impl ProductPushRequest {
    pub fn into_command(self, conversation_id: Uuid) -> ProductPushCommand {
        ProductPushCommand {
            conversation_id,
            product_ids: self.product_ids,
            body_text: self.body_text,
            metadata: self.metadata.unwrap_or(Value::Object(Default::default())),
            client_message_id: self.client_message_id,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AttachmentResponse {
    pub id: Uuid,
    pub storage_bucket: String,
    pub storage_path: String,
    pub file_name: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub payload: Value,
    pub public_url: Option<String>,
    pub signed_download_url: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<ResolvedAttachment> for AttachmentResponse {
    fn from(value: ResolvedAttachment) -> Self {
        Self {
            id: value.attachment.id,
            storage_bucket: value.attachment.storage_bucket,
            storage_path: value.attachment.storage_path,
            file_name: value.attachment.file_name,
            mime_type: value.attachment.mime_type,
            size_bytes: value.attachment.size_bytes,
            payload: value.attachment.attachment_payload,
            public_url: value.attachment.public_url,
            signed_download_url: value.signed_download_url,
            created_at: value.attachment.created_at,
            updated_at: value.attachment.updated_at,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct MessageResponse {
    pub id: Uuid,
    pub shop_id: Uuid,
    pub conversation_id: Uuid,
    pub customer_id: Option<Uuid>,
    pub operator_id: Option<Uuid>,
    pub sender_type: String,
    pub message_type: String,
    pub body_text: Option<String>,
    pub payload: Value,
    pub metadata: Value,
    pub client_message_id: Option<Uuid>,
    pub sent_at: DateTime<Utc>,
    pub attachments: Vec<AttachmentResponse>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<MessageEnvelope> for MessageResponse {
    fn from(value: MessageEnvelope) -> Self {
        Self {
            id: value.message.id,
            shop_id: value.message.shop_id,
            conversation_id: value.message.conversation_id,
            customer_id: value.message.customer_id,
            operator_id: value.message.operator_id,
            sender_type: value.message.sender_type.to_string(),
            message_type: value.message.message_type.to_string(),
            body_text: value.message.body_text,
            payload: value.message.payload,
            metadata: value.message.metadata,
            client_message_id: value.message.client_message_id,
            sent_at: value.message.sent_at,
            attachments: value.attachments.into_iter().map(Into::into).collect(),
            created_at: value.message.created_at,
            updated_at: value.message.updated_at,
        }
    }
}

#[derive(FromForm)]
pub struct AttachmentUploadForm<'r> {
    pub body_text: Option<String>,
    pub client_message_id: Option<String>,
    pub file_name: Option<String>,
    pub mime_type: Option<String>,
    pub file: TempFile<'r>,
}
