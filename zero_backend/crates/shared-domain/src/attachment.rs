use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attachment {
    pub id: Uuid,
    pub shop_id: Uuid,
    pub conversation_id: Uuid,
    pub message_id: Uuid,
    pub storage_provider: String,
    pub storage_bucket: String,
    pub storage_path: String,
    pub public_url: Option<String>,
    pub file_name: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub width_px: Option<i32>,
    pub height_px: Option<i32>,
    pub checksum_sha256: Option<String>,
    pub attachment_payload: Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
