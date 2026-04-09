use chrono::{DateTime, Utc};
use rocket::form::FromForm;
use serde::Serialize;
use shared_config::SupabaseConfig;
use uuid::Uuid;

pub const REALTIME_TOKEN_ENDPOINT: &str = "/realtime/session";

#[derive(Debug, Clone, Serialize)]
pub struct FrontendRealtimeBootstrap {
    pub enabled: bool,
    pub project_url: String,
    pub anon_key: String,
    pub token_endpoint: String,
}

impl FrontendRealtimeBootstrap {
    pub fn from_config(config: &SupabaseConfig) -> Self {
        Self {
            enabled: config.realtime.enabled,
            project_url: config.project_url.clone(),
            anon_key: config.anon_key.clone(),
            token_endpoint: REALTIME_TOKEN_ENDPOINT.to_owned(),
        }
    }
}

#[derive(Debug, Clone, FromForm)]
pub struct RealtimeSessionQuery {
    pub conversation_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RealtimeSessionResponse {
    pub access_token: String,
    pub expires_at: DateTime<Utc>,
    pub actor_type: String,
    pub shop_id: Uuid,
    pub conversation_id: Option<Uuid>,
}
