use anyhow::Result;
use chrono::{DateTime, Utc};
use serde_json::Value;
use shared_db::DatabasePool;
use shared_domain::Attachment;
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Clone)]
pub struct AttachmentRepository {
    database: DatabasePool,
}

#[derive(Debug, Clone)]
pub struct CreateAttachmentRecord {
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
}

impl AttachmentRepository {
    pub fn new(database: DatabasePool) -> Self {
        Self { database }
    }

    pub async fn find_by_id(
        &self,
        shop_id: Uuid,
        attachment_id: Uuid,
    ) -> Result<Option<Attachment>> {
        let row = sqlx::query_as::<_, AttachmentRow>(
            r#"
            SELECT
                id,
                shop_id,
                conversation_id,
                message_id,
                storage_provider,
                storage_bucket,
                storage_path,
                public_url,
                file_name,
                mime_type,
                size_bytes,
                width_px,
                height_px,
                checksum_sha256,
                attachment_payload,
                created_at,
                updated_at
            FROM public.attachments
            WHERE shop_id = $1
              AND id = $2
            "#,
        )
        .bind(shop_id)
        .bind(attachment_id)
        .fetch_optional(self.database.pool())
        .await?;

        Ok(row.map(Into::into))
    }

    pub async fn create(&self, record: &CreateAttachmentRecord) -> Result<Attachment> {
        let row = sqlx::query_as::<_, AttachmentRow>(
            r#"
            INSERT INTO public.attachments (
                shop_id,
                conversation_id,
                message_id,
                storage_provider,
                storage_bucket,
                storage_path,
                public_url,
                file_name,
                mime_type,
                size_bytes,
                width_px,
                height_px,
                checksum_sha256,
                attachment_payload
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
            RETURNING
                id,
                shop_id,
                conversation_id,
                message_id,
                storage_provider,
                storage_bucket,
                storage_path,
                public_url,
                file_name,
                mime_type,
                size_bytes,
                width_px,
                height_px,
                checksum_sha256,
                attachment_payload,
                created_at,
                updated_at
            "#,
        )
        .bind(record.shop_id)
        .bind(record.conversation_id)
        .bind(record.message_id)
        .bind(&record.storage_provider)
        .bind(&record.storage_bucket)
        .bind(&record.storage_path)
        .bind(&record.public_url)
        .bind(&record.file_name)
        .bind(&record.mime_type)
        .bind(record.size_bytes)
        .bind(record.width_px)
        .bind(record.height_px)
        .bind(&record.checksum_sha256)
        .bind(&record.attachment_payload)
        .fetch_one(self.database.pool())
        .await?;

        Ok(row.into())
    }

    pub async fn list_by_message_ids(
        &self,
        shop_id: Uuid,
        message_ids: &[Uuid],
    ) -> Result<Vec<Attachment>> {
        if message_ids.is_empty() {
            return Ok(vec![]);
        }

        let rows = sqlx::query_as::<_, AttachmentRow>(
            r#"
            SELECT
                id,
                shop_id,
                conversation_id,
                message_id,
                storage_provider,
                storage_bucket,
                storage_path,
                public_url,
                file_name,
                mime_type,
                size_bytes,
                width_px,
                height_px,
                checksum_sha256,
                attachment_payload,
                created_at,
                updated_at
            FROM public.attachments
            WHERE shop_id = $1
              AND message_id = ANY($2)
            ORDER BY created_at ASC
            "#,
        )
        .bind(shop_id)
        .bind(message_ids)
        .fetch_all(self.database.pool())
        .await?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    pub async fn update_payload(
        &self,
        shop_id: Uuid,
        attachment_id: Uuid,
        payload_patch: Value,
    ) -> Result<Option<Attachment>> {
        let row = sqlx::query_as::<_, AttachmentRow>(
            r#"
            UPDATE public.attachments
            SET
                attachment_payload = attachment_payload || $3,
                updated_at = now()
            WHERE shop_id = $1
              AND id = $2
            RETURNING
                id,
                shop_id,
                conversation_id,
                message_id,
                storage_provider,
                storage_bucket,
                storage_path,
                public_url,
                file_name,
                mime_type,
                size_bytes,
                width_px,
                height_px,
                checksum_sha256,
                attachment_payload,
                created_at,
                updated_at
            "#,
        )
        .bind(shop_id)
        .bind(attachment_id)
        .bind(payload_patch)
        .fetch_optional(self.database.pool())
        .await?;

        Ok(row.map(Into::into))
    }
}

#[derive(Debug, FromRow)]
struct AttachmentRow {
    id: Uuid,
    shop_id: Uuid,
    conversation_id: Uuid,
    message_id: Uuid,
    storage_provider: String,
    storage_bucket: String,
    storage_path: String,
    public_url: Option<String>,
    file_name: String,
    mime_type: String,
    size_bytes: i64,
    width_px: Option<i32>,
    height_px: Option<i32>,
    checksum_sha256: Option<String>,
    attachment_payload: Value,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<AttachmentRow> for Attachment {
    fn from(value: AttachmentRow) -> Self {
        Self {
            id: value.id,
            shop_id: value.shop_id,
            conversation_id: value.conversation_id,
            message_id: value.message_id,
            storage_provider: value.storage_provider,
            storage_bucket: value.storage_bucket,
            storage_path: value.storage_path,
            public_url: value.public_url,
            file_name: value.file_name,
            mime_type: value.mime_type,
            size_bytes: value.size_bytes,
            width_px: value.width_px,
            height_px: value.height_px,
            checksum_sha256: value.checksum_sha256,
            attachment_payload: value.attachment_payload,
            created_at: value.created_at,
            updated_at: value.updated_at,
        }
    }
}
