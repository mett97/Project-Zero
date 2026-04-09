use crate::{
    error::{ApiError, ApiResult},
    guards::{ActorKind, AuthenticatedActor},
};
use serde_json::Value;
use shared_domain::{Conversation, SenderType};
use uuid::Uuid;

pub fn require_operator(actor: &AuthenticatedActor) -> ApiResult<()> {
    match actor.kind {
        ActorKind::Operator { .. } => Ok(()),
        ActorKind::Widget { .. } => Err(ApiError::Forbidden(
            "operator permissions required".to_owned(),
        )),
    }
}

pub fn authorize_conversation_access(
    actor: &AuthenticatedActor,
    conversation: &Conversation,
) -> ApiResult<()> {
    if actor.shop_id != conversation.shop_id {
        return Err(ApiError::Forbidden(
            "conversation does not belong to actor shop".to_owned(),
        ));
    }

    match &actor.kind {
        ActorKind::Operator { .. } => Ok(()),
        ActorKind::Widget {
            customer_id,
            session_token,
        } => {
            let Some(expected_session_token) =
                widget_session_token(&conversation.conversation_payload)
            else {
                return Err(ApiError::Forbidden(
                    "conversation is not widget-accessible".to_owned(),
                ));
            };

            let Some(provided_session_token) = session_token.as_deref() else {
                return Err(ApiError::Forbidden(
                    "missing widget session token".to_owned(),
                ));
            };

            if provided_session_token != expected_session_token {
                return Err(ApiError::Forbidden(
                    "invalid widget session token".to_owned(),
                ));
            }

            if let (Some(actor_customer_id), Some(conversation_customer_id)) =
                (customer_id, conversation.customer_id)
            {
                if *actor_customer_id != conversation_customer_id {
                    return Err(ApiError::Forbidden(
                        "customer is not allowed to access this conversation".to_owned(),
                    ));
                }
            }

            Ok(())
        }
    }
}

pub fn actor_message_identity(
    actor: &AuthenticatedActor,
) -> ApiResult<(SenderType, Option<Uuid>, Option<Uuid>)> {
    match &actor.kind {
        ActorKind::Operator { operator_id } => Ok((SenderType::Operator, None, *operator_id)),
        ActorKind::Widget { customer_id, .. } => Ok((SenderType::Customer, *customer_id, None)),
    }
}

pub fn widget_session_token(payload: &Value) -> Option<&str> {
    payload.get("widget_session_token").and_then(Value::as_str)
}

pub fn sanitized_conversation_payload(payload: &Value) -> Value {
    let mut payload = payload.clone();
    if let Some(object) = payload.as_object_mut() {
        object.remove("widget_session_token");
    }

    payload
}
