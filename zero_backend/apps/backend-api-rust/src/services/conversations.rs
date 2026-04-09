use crate::{
    error::{ApiError, ApiResult},
    guards::AuthenticatedActor,
    realtime::{
        conversation_channel, conversation_presence_channel, shop_conversations_channel,
        ConversationRealtimeMetadata,
    },
    repositories::{
        ConversationRepository, CreateConversationRecord, CreateRealtimeEventRecord,
        RealtimeEventRepository, UpdateConversationRecord,
    },
    services::access::{authorize_conversation_access, require_operator},
};
use chrono::{DateTime, Duration, Utc};
use serde_json::{json, Value};
use shared_domain::{Conversation, ConversationStatus};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ListConversationsParams {
    pub shop_id: Uuid,
    pub status: Option<ConversationStatus>,
    pub assigned_operator_id: Option<Uuid>,
    pub customer_id: Option<Uuid>,
    pub limit: i64,
}

#[derive(Debug, Clone)]
pub struct CreateConversationCommand {
    pub customer_id: Option<Uuid>,
    pub assigned_operator_id: Option<Uuid>,
    pub subject: Option<String>,
    pub channel: Option<String>,
    pub priority: i16,
    pub conversation_payload: Value,
}

#[derive(Debug, Clone)]
pub struct UpdateConversationCommand {
    pub subject: Option<String>,
    pub priority: Option<i16>,
    pub payload_patch: Value,
}

#[derive(Debug, Clone)]
pub struct CreateConversationResult {
    pub conversation: Conversation,
    pub widget_session_token: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TypingEventAccepted {
    pub realtime: ConversationRealtimeMetadata,
    pub expires_at: DateTime<Utc>,
}

#[derive(Clone)]
pub struct ConversationService {
    repository: ConversationRepository,
    realtime_events: RealtimeEventRepository,
}

impl ConversationService {
    pub fn new(
        repository: ConversationRepository,
        realtime_events: RealtimeEventRepository,
    ) -> Self {
        Self {
            repository,
            realtime_events,
        }
    }

    pub async fn get_by_id(
        &self,
        actor: &AuthenticatedActor,
        conversation_id: Uuid,
    ) -> ApiResult<Conversation> {
        let conversation = self
            .repository
            .find_by_id(actor.shop_id, conversation_id)
            .await?
            .ok_or_else(|| {
                ApiError::NotFound(format!("conversation `{conversation_id}` not found"))
            })?;

        authorize_conversation_access(actor, &conversation)?;
        Ok(conversation)
    }

    pub async fn list_by_shop(
        &self,
        actor: &AuthenticatedActor,
        params: ListConversationsParams,
    ) -> ApiResult<Vec<Conversation>> {
        require_operator(actor)?;

        self.repository
            .list_by_shop(
                params.shop_id,
                params.status.as_ref(),
                params.assigned_operator_id,
                params.customer_id,
                params.limit,
            )
            .await
            .map_err(Into::into)
    }

    pub async fn create_conversation(
        &self,
        actor: &AuthenticatedActor,
        command: CreateConversationCommand,
    ) -> ApiResult<CreateConversationResult> {
        let widget_session_token = if actor.is_widget() {
            Some(
                actor
                    .session_token()
                    .map(str::to_owned)
                    .or_else(|| {
                        extract_or_generate_widget_session_token(&command.conversation_payload)
                    })
                    .unwrap_or_else(generate_widget_session_token),
            )
        } else {
            None
        };

        let payload = build_conversation_payload(
            &command.conversation_payload,
            widget_session_token.as_deref(),
        );
        let assigned_operator_id = if actor.is_operator() {
            command.assigned_operator_id.or(actor.operator_id())
        } else {
            None
        };
        let status = derive_initial_status(assigned_operator_id);
        let customer_id = if actor.is_operator() {
            command.customer_id
        } else {
            actor.customer_id()
        };
        let channel = if actor.is_operator() {
            command
                .channel
                .unwrap_or_else(|| default_channel_for_actor(actor).to_owned())
        } else {
            default_channel_for_actor(actor).to_owned()
        };
        let priority = if actor.is_operator() {
            command.priority
        } else {
            0
        };

        let conversation = self
            .repository
            .create(&CreateConversationRecord {
                shop_id: actor.shop_id,
                customer_id,
                assigned_operator_id,
                status,
                channel,
                subject: trim_to_option(command.subject),
                priority,
                conversation_payload: payload,
            })
            .await?;

        Ok(CreateConversationResult {
            conversation,
            widget_session_token,
        })
    }

    pub async fn update_conversation(
        &self,
        actor: &AuthenticatedActor,
        conversation_id: Uuid,
        command: UpdateConversationCommand,
    ) -> ApiResult<Conversation> {
        require_operator(actor)?;
        let conversation = self.get_by_id(actor, conversation_id).await?;

        let updated = self
            .repository
            .update(&UpdateConversationRecord {
                shop_id: conversation.shop_id,
                conversation_id,
                subject: trim_to_option(command.subject),
                priority: command.priority,
                payload_patch: command.payload_patch,
            })
            .await?
            .ok_or_else(|| {
                ApiError::NotFound(format!("conversation `{conversation_id}` not found"))
            })?;

        Ok(updated)
    }

    pub async fn assign(
        &self,
        actor: &AuthenticatedActor,
        conversation_id: Uuid,
        operator_id: Option<Uuid>,
    ) -> ApiResult<Conversation> {
        require_operator(actor)?;
        let conversation = self.get_by_id(actor, conversation_id).await?;
        let operator_id = operator_id
            .or(actor.operator_id())
            .or(conversation.assigned_operator_id)
            .ok_or_else(|| {
                ApiError::validation("operator_id is required to assign a conversation")
            })?;

        self.repository
            .assign(actor.shop_id, conversation_id, operator_id)
            .await?
            .ok_or_else(|| {
                ApiError::NotFound(format!("conversation `{conversation_id}` not found"))
            })
    }

    pub async fn close(
        &self,
        actor: &AuthenticatedActor,
        conversation_id: Uuid,
    ) -> ApiResult<Conversation> {
        require_operator(actor)?;
        self.get_by_id(actor, conversation_id).await?;

        self.repository
            .close(actor.shop_id, conversation_id)
            .await?
            .ok_or_else(|| {
                ApiError::NotFound(format!("conversation `{conversation_id}` not found"))
            })
    }

    pub async fn reopen(
        &self,
        actor: &AuthenticatedActor,
        conversation_id: Uuid,
    ) -> ApiResult<Conversation> {
        require_operator(actor)?;
        self.get_by_id(actor, conversation_id).await?;

        self.repository
            .reopen(actor.shop_id, conversation_id)
            .await?
            .ok_or_else(|| {
                ApiError::NotFound(format!("conversation `{conversation_id}` not found"))
            })
    }

    pub async fn mark_read(
        &self,
        actor: &AuthenticatedActor,
        conversation_id: Uuid,
        last_read_message_id: Option<Uuid>,
    ) -> ApiResult<Conversation> {
        let conversation = self.get_by_id(actor, conversation_id).await?;
        let read_at = Utc::now();

        if actor.is_operator() {
            let operator_id = actor
                .operator_id()
                .or(conversation.assigned_operator_id)
                .ok_or_else(|| {
                    ApiError::validation("operator_id is required to mark operator read")
                })?;

            self.repository
                .mark_operator_read(
                    actor.shop_id,
                    conversation.id,
                    operator_id,
                    read_at,
                    last_read_message_id,
                )
                .await?
                .ok_or_else(|| {
                    ApiError::NotFound(format!("conversation `{conversation_id}` not found"))
                })
        } else {
            self.repository
                .mark_customer_read(
                    actor.shop_id,
                    conversation.id,
                    read_at,
                    last_read_message_id,
                )
                .await?
                .ok_or_else(|| {
                    ApiError::NotFound(format!("conversation `{conversation_id}` not found"))
                })
        }
    }

    pub async fn record_typing(
        &self,
        actor: &AuthenticatedActor,
        conversation_id: Uuid,
        is_typing: bool,
    ) -> ApiResult<TypingEventAccepted> {
        let conversation = self.get_by_id(actor, conversation_id).await?;
        let realtime = ConversationRealtimeMetadata::new(conversation.shop_id, conversation.id);
        let expires_at = Utc::now() + Duration::seconds(10);

        self.realtime_events
            .create(&CreateRealtimeEventRecord {
                shop_id: conversation.shop_id,
                conversation_id: Some(conversation.id),
                message_id: None,
                source_table: "typing".to_owned(),
                operation: "UPSERT".to_owned(),
                primary_channel: conversation_presence_channel(conversation.id),
                secondary_channel: Some(conversation_channel(conversation.id)),
                payload: json!({
                    "event": "typing",
                    "is_typing": is_typing,
                    "expires_at": expires_at,
                    "actor_type": if actor.is_operator() { "operator" } else { "widget" },
                    "operator_id": actor.operator_id(),
                    "customer_id": actor.customer_id(),
                    "conversation_id": conversation.id,
                    "shop_id": conversation.shop_id,
                    "shop_channel": shop_conversations_channel(conversation.shop_id),
                }),
            })
            .await?;

        Ok(TypingEventAccepted {
            realtime,
            expires_at,
        })
    }
}

fn generate_widget_session_token() -> String {
    Uuid::new_v4().simple().to_string()
}

fn extract_or_generate_widget_session_token(payload: &Value) -> Option<String> {
    payload
        .get("widget_session_token")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn build_conversation_payload(base: &Value, widget_session_token: Option<&str>) -> Value {
    let mut payload = base.clone();
    if !payload.is_object() {
        payload = json!({});
    }

    if let Some(object) = payload.as_object_mut() {
        if let Some(widget_session_token) = widget_session_token {
            object.insert(
                "widget_session_token".to_owned(),
                Value::String(widget_session_token.to_owned()),
            );
        }
        object
            .entry("created_via".to_owned())
            .or_insert_with(|| Value::String("api".to_owned()));
    }

    payload
}

fn derive_initial_status(assigned_operator_id: Option<Uuid>) -> ConversationStatus {
    if assigned_operator_id.is_some() {
        ConversationStatus::Assigned
    } else {
        ConversationStatus::Waiting
    }
}

fn default_channel_for_actor(actor: &AuthenticatedActor) -> &'static str {
    if actor.is_operator() {
        "dashboard"
    } else {
        "web_widget"
    }
}

fn trim_to_option(value: Option<String>) -> Option<String> {
    value.and_then(|candidate| {
        let trimmed = candidate.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::{build_conversation_payload, derive_initial_status, generate_widget_session_token};
    use serde_json::json;
    use shared_domain::ConversationStatus;
    use uuid::Uuid;

    #[test]
    fn conversation_creation_generates_widget_token() {
        let token = generate_widget_session_token();
        let payload = build_conversation_payload(&json!({ "source": "widget" }), Some(&token));

        assert_eq!(
            payload["widget_session_token"].as_str(),
            Some(token.as_str())
        );
        assert_eq!(payload["source"].as_str(), Some("widget"));
    }

    #[test]
    fn assign_close_and_reopen_status_logic_is_consistent() {
        assert_eq!(derive_initial_status(None), ConversationStatus::Waiting);
        assert_eq!(
            derive_initial_status(Some(Uuid::new_v4())),
            ConversationStatus::Assigned
        );
        assert_eq!(ConversationStatus::Closed.to_string(), "closed");
    }
}
