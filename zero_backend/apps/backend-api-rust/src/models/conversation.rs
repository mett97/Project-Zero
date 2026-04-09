use chrono::{DateTime, Utc};
use rocket::form::FromForm;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use shared_domain::{Conversation, ConversationStatus};
use uuid::Uuid;

use crate::{
    error::{ApiError, ApiResult},
    models::common::{normalize_limit, trim_to_option},
    realtime::ConversationRealtimeMetadata,
    services::{
        access::sanitized_conversation_payload,
        conversations::{CreateConversationResult, ListConversationsParams, TypingEventAccepted},
    },
};

#[derive(Debug, Clone, FromForm)]
pub struct ConversationListQuery {
    pub status: Option<String>,
    pub assigned_operator_id: Option<String>,
    pub customer_id: Option<String>,
    pub limit: Option<i64>,
}

impl ConversationListQuery {
    pub fn into_params(self, shop_id: Uuid) -> ApiResult<ListConversationsParams> {
        Ok(ListConversationsParams {
            shop_id,
            status: self
                .status
                .map(|value| value.parse::<ConversationStatus>())
                .transpose()
                .map_err(crate::error::ApiError::validation)?,
            assigned_operator_id: self
                .assigned_operator_id
                .map(|value| value.parse::<Uuid>())
                .transpose()
                .map_err(|_| crate::error::ApiError::validation("invalid assigned_operator_id"))?,
            customer_id: self
                .customer_id
                .map(|value| value.parse::<Uuid>())
                .transpose()
                .map_err(|_| crate::error::ApiError::validation("invalid customer_id"))?,
            limit: normalize_limit(self.limit)?,
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateConversationRequest {
    pub customer_id: Option<Uuid>,
    pub assigned_operator_id: Option<Uuid>,
    pub subject: Option<String>,
    pub channel: Option<String>,
    pub priority: Option<i16>,
    pub conversation_payload: Option<Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateConversationRequest {
    pub subject: Option<String>,
    pub priority: Option<i16>,
    pub conversation_payload_patch: Option<Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssignConversationRequest {
    pub operator_id: Option<Uuid>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SetConversationStatusRequest {
    pub closed: Option<bool>,
    pub status: Option<String>,
}

impl SetConversationStatusRequest {
    pub fn should_close(self) -> ApiResult<bool> {
        let status_hint = self.status_hint()?;

        match (self.closed, status_hint) {
            (Some(closed), Some(status_hint)) if closed != status_hint => {
                Err(ApiError::validation(
                    "closed and status cannot express conflicting conversation states",
                ))
            }
            (Some(closed), _) => Ok(closed),
            (_, Some(status_hint)) => Ok(status_hint),
            _ => Err(ApiError::validation("closed or status is required")),
        }
    }

    fn status_hint(&self) -> ApiResult<Option<bool>> {
        let Some(status) = trim_to_option(self.status.clone()) else {
            return Ok(None);
        };

        match status.to_ascii_lowercase().as_str() {
            "closed" => Ok(Some(true)),
            "waiting" | "assigned" | "open" => Ok(Some(false)),
            _ => Err(ApiError::validation(
                "status must be one of: closed, waiting, assigned, open",
            )),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct MarkConversationReadRequest {
    pub last_read_message_id: Option<Uuid>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TypingRequest {
    pub is_typing: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConversationResponse {
    pub id: Uuid,
    pub shop_id: Uuid,
    pub customer_id: Option<Uuid>,
    pub assigned_operator_id: Option<Uuid>,
    pub status: String,
    pub channel: String,
    pub subject: Option<String>,
    pub last_message_preview: Option<String>,
    pub unread_count_operator: i32,
    pub unread_count_customer: i32,
    pub last_message_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
    pub conversation_payload: Value,
    pub realtime: ConversationRealtimeMetadata,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl ConversationResponse {
    pub fn from_domain(value: Conversation) -> Self {
        Self {
            id: value.id,
            shop_id: value.shop_id,
            customer_id: value.customer_id,
            assigned_operator_id: value.assigned_operator_id,
            status: value.status.to_string(),
            channel: value.channel,
            subject: value.subject,
            last_message_preview: value.last_message_preview,
            unread_count_operator: value.unread_count_operator,
            unread_count_customer: value.unread_count_customer,
            last_message_at: value.last_message_at,
            closed_at: value.closed_at,
            conversation_payload: sanitized_conversation_payload(&value.conversation_payload),
            realtime: ConversationRealtimeMetadata::new(value.shop_id, value.id),
            created_at: value.created_at,
            updated_at: value.updated_at,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CreateConversationResponse {
    pub conversation: ConversationResponse,
    pub widget_session_token: Option<String>,
}

impl From<CreateConversationResult> for CreateConversationResponse {
    fn from(value: CreateConversationResult) -> Self {
        Self {
            conversation: ConversationResponse::from_domain(value.conversation),
            widget_session_token: value.widget_session_token,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct TypingResponse {
    pub accepted: bool,
    pub expires_at: DateTime<Utc>,
    pub realtime: ConversationRealtimeMetadata,
}

impl From<TypingEventAccepted> for TypingResponse {
    fn from(value: TypingEventAccepted) -> Self {
        Self {
            accepted: true,
            expires_at: value.expires_at,
            realtime: value.realtime,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SetConversationStatusRequest;

    #[test]
    fn status_request_accepts_closed_boolean() {
        assert!(SetConversationStatusRequest {
            closed: Some(true),
            status: None,
        }
        .should_close()
        .expect("closed=true should parse"));

        assert!(!SetConversationStatusRequest {
            closed: Some(false),
            status: None,
        }
        .should_close()
        .expect("closed=false should parse"));
    }

    #[test]
    fn status_request_accepts_status_aliases() {
        assert!(SetConversationStatusRequest {
            closed: None,
            status: Some("closed".to_owned()),
        }
        .should_close()
        .expect("closed status should parse"));

        assert!(!SetConversationStatusRequest {
            closed: None,
            status: Some("waiting".to_owned()),
        }
        .should_close()
        .expect("waiting status should parse"));
    }

    #[test]
    fn status_request_rejects_conflicting_fields() {
        let error = SetConversationStatusRequest {
            closed: Some(false),
            status: Some("closed".to_owned()),
        }
        .should_close()
        .expect_err("conflicting payload must fail");

        assert_eq!(
            error.to_string(),
            "closed and status cannot express conflicting conversation states"
        );
    }
}
