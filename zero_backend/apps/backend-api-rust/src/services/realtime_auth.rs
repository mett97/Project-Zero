use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::{DateTime, Duration, Utc};
use hmac::{Hmac, Mac};
use serde::Serialize;
use sha2::Sha256;
use shared_config::ApiConfig;
use uuid::Uuid;

use crate::{
    error::{ApiError, ApiResult},
    guards::{ActorKind, AuthenticatedActor},
};

const REALTIME_TOKEN_TTL_MINUTES: i64 = 15;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone)]
pub struct RealtimeSession {
    pub access_token: String,
    pub expires_at: DateTime<Utc>,
    pub actor_type: &'static str,
    pub shop_id: Uuid,
    pub conversation_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize)]
struct RealtimeJwtClaims {
    aud: &'static str,
    exp: i64,
    iat: i64,
    nbf: i64,
    iss: &'static str,
    sub: String,
    role: &'static str,
    actor_type: &'static str,
    shop_id: String,
    operator_id: Option<String>,
    customer_id: Option<String>,
    conversation_id: Option<String>,
    widget_session_token: Option<String>,
    app_metadata: RealtimeAppMetadata,
}

#[derive(Debug, Clone, Serialize)]
struct RealtimeAppMetadata {
    actor_type: &'static str,
    shop_id: String,
    operator_id: Option<String>,
    customer_id: Option<String>,
    conversation_id: Option<String>,
    widget_session_token: Option<String>,
}

pub fn issue_realtime_session(
    config: &ApiConfig,
    actor: &AuthenticatedActor,
    conversation_id: Option<Uuid>,
) -> ApiResult<RealtimeSession> {
    let now = Utc::now();
    let expires_at = now + Duration::minutes(REALTIME_TOKEN_TTL_MINUTES);
    let actor_type = match actor.kind {
        ActorKind::Operator { .. } => "operator",
        ActorKind::Widget { .. } => "widget",
    };
    let shop_id = actor.shop_id.to_string();
    let operator_id = actor.operator_id().map(|value| value.to_string());
    let customer_id = actor.customer_id().map(|value| value.to_string());
    let widget_session_token = actor.session_token().map(str::to_owned);

    if actor.is_widget() && conversation_id.is_none() {
        return Err(ApiError::validation(
            "conversation_id is required for widget realtime sessions",
        ));
    }

    if actor.is_widget() && widget_session_token.is_none() {
        return Err(ApiError::Forbidden(
            "missing widget session token for realtime session".to_owned(),
        ));
    }

    let conversation_id_claim = conversation_id.map(|value| value.to_string());
    let claims = RealtimeJwtClaims {
        aud: "authenticated",
        exp: expires_at.timestamp(),
        iat: now.timestamp(),
        nbf: now.timestamp(),
        iss: "zero-backend",
        sub: subject(actor, conversation_id),
        role: "authenticated",
        actor_type,
        shop_id: shop_id.clone(),
        operator_id: operator_id.clone(),
        customer_id: customer_id.clone(),
        conversation_id: conversation_id_claim.clone(),
        widget_session_token: widget_session_token.clone(),
        app_metadata: RealtimeAppMetadata {
            actor_type,
            shop_id,
            operator_id,
            customer_id,
            conversation_id: conversation_id_claim,
            widget_session_token,
        },
    };
    let access_token = encode_hs256(&config.supabase.realtime.jwt_secret, &claims)?;

    Ok(RealtimeSession {
        access_token,
        expires_at,
        actor_type,
        shop_id: actor.shop_id,
        conversation_id,
    })
}

fn subject(actor: &AuthenticatedActor, conversation_id: Option<Uuid>) -> String {
    match actor.kind {
        ActorKind::Operator { operator_id } => operator_id
            .map(|value| format!("operator:{value}"))
            .unwrap_or_else(|| format!("operator-shop:{}", actor.shop_id)),
        ActorKind::Widget {
            customer_id,
            ref session_token,
        } => {
            let identity = customer_id
                .map(|value| format!("customer:{value}"))
                .or_else(|| {
                    session_token
                        .as_ref()
                        .map(|value| format!("widget:{value}"))
                })
                .unwrap_or_else(|| format!("widget-shop:{}", actor.shop_id));
            match conversation_id {
                Some(conversation_id) => format!("{identity}:conversation:{conversation_id}"),
                None => identity,
            }
        }
    }
}

fn encode_hs256<T: Serialize>(secret: &str, claims: &T) -> ApiResult<String> {
    let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"HS256","typ":"JWT"}"#);
    let payload_json =
        serde_json::to_vec(claims).map_err(|error| ApiError::Internal(error.into()))?;
    let payload = URL_SAFE_NO_PAD.encode(payload_json);
    let signing_input = format!("{header}.{payload}");
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|error| ApiError::Internal(anyhow::anyhow!(error.to_string())))?;
    mac.update(signing_input.as_bytes());
    let signature = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    Ok(format!("{signing_input}.{signature}"))
}

#[cfg(test)]
mod tests {
    use super::issue_realtime_session;
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    use serde_json::Value;
    use shared_config::ApiConfig;
    use uuid::Uuid;

    use crate::guards::{ActorKind, AuthenticatedActor};

    fn decode_payload(token: &str) -> Value {
        let encoded = token.split('.').nth(1).expect("jwt payload");
        let decoded = URL_SAFE_NO_PAD.decode(encoded).expect("payload decode");
        serde_json::from_slice(&decoded).expect("payload json")
    }

    #[test]
    fn operator_tokens_are_shop_scoped() {
        let config = ApiConfig::for_tests();
        let actor = AuthenticatedActor {
            shop_id: Uuid::parse_str("11111111-1111-4111-8111-111111111111").expect("shop uuid"),
            kind: ActorKind::Operator {
                operator_id: Some(
                    Uuid::parse_str("22222222-2222-4222-8222-222222222222").expect("operator uuid"),
                ),
            },
        };

        let session = issue_realtime_session(&config, &actor, None).expect("realtime session");
        let payload = decode_payload(&session.access_token);

        assert_eq!(payload["role"], "authenticated");
        assert_eq!(payload["actor_type"], "operator");
        assert_eq!(payload["shop_id"], actor.shop_id.to_string());
        assert_eq!(
            payload["operator_id"],
            "22222222-2222-4222-8222-222222222222"
        );
        assert!(payload["widget_session_token"].is_null());
    }

    #[test]
    fn widget_tokens_are_conversation_scoped() {
        let config = ApiConfig::for_tests();
        let conversation_id =
            Uuid::parse_str("33333333-3333-4333-8333-333333333333").expect("conversation uuid");
        let actor = AuthenticatedActor {
            shop_id: Uuid::parse_str("11111111-1111-4111-8111-111111111111").expect("shop uuid"),
            kind: ActorKind::Widget {
                customer_id: Some(
                    Uuid::parse_str("44444444-4444-4444-8444-444444444444").expect("customer uuid"),
                ),
                session_token: Some("widget-session-token".to_owned()),
            },
        };

        let session = issue_realtime_session(&config, &actor, Some(conversation_id))
            .expect("realtime session");
        let payload = decode_payload(&session.access_token);

        assert_eq!(payload["actor_type"], "widget");
        assert_eq!(payload["conversation_id"], conversation_id.to_string());
        assert_eq!(
            payload["customer_id"],
            "44444444-4444-4444-8444-444444444444"
        );
        assert_eq!(payload["widget_session_token"], "widget-session-token");
    }
}
