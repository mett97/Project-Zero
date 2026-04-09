use anyhow::{anyhow, Result};
use chrono::{DateTime, Utc};
use serde_json::Value;
use shared_db::DatabasePool;
use shared_domain::{WebhookEvent, WebhookStatus};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Clone)]
pub struct WebhookRepository {
    database: DatabasePool,
}

#[derive(Debug, Clone)]
pub struct NewWebhookEventRecord {
    pub shop_id: Uuid,
    pub topic: String,
    pub webhook_id: Option<String>,
    pub headers: Value,
    pub payload: Value,
}

impl WebhookRepository {
    pub fn new(database: DatabasePool) -> Self {
        Self { database }
    }

    pub async fn find_by_delivery(
        &self,
        shop_id: Uuid,
        topic: &str,
        webhook_id: &str,
    ) -> Result<Option<WebhookEvent>> {
        let row = sqlx::query_as::<_, WebhookEventRow>(
            r#"
            SELECT
                id,
                shop_id,
                topic,
                webhook_id,
                status::text AS status,
                headers,
                payload,
                received_at,
                processed_at,
                attempts,
                error_message,
                created_at,
                updated_at
            FROM public.webhook_events
            WHERE shop_id = $1
              AND topic = $2
              AND webhook_id = $3
            "#,
        )
        .bind(shop_id)
        .bind(topic)
        .bind(webhook_id)
        .fetch_optional(self.database.pool())
        .await?;

        row.map(TryInto::try_into).transpose()
    }

    pub async fn create(&self, record: &NewWebhookEventRecord) -> Result<WebhookEvent> {
        let row = sqlx::query_as::<_, WebhookEventRow>(
            r#"
            INSERT INTO public.webhook_events (
                shop_id,
                topic,
                webhook_id,
                headers,
                payload
            )
            VALUES ($1, $2, $3, $4, $5)
            RETURNING
                id,
                shop_id,
                topic,
                webhook_id,
                status::text AS status,
                headers,
                payload,
                received_at,
                processed_at,
                attempts,
                error_message,
                created_at,
                updated_at
            "#,
        )
        .bind(record.shop_id)
        .bind(&record.topic)
        .bind(&record.webhook_id)
        .bind(&record.headers)
        .bind(&record.payload)
        .fetch_one(self.database.pool())
        .await?;

        row.try_into()
    }

    pub async fn find_by_id(
        &self,
        shop_id: Uuid,
        webhook_event_id: Uuid,
    ) -> Result<Option<WebhookEvent>> {
        let row = sqlx::query_as::<_, WebhookEventRow>(
            r#"
            SELECT
                id,
                shop_id,
                topic,
                webhook_id,
                status::text AS status,
                headers,
                payload,
                received_at,
                processed_at,
                attempts,
                error_message,
                created_at,
                updated_at
            FROM public.webhook_events
            WHERE shop_id = $1
              AND id = $2
            "#,
        )
        .bind(shop_id)
        .bind(webhook_event_id)
        .fetch_optional(self.database.pool())
        .await?;

        row.map(TryInto::try_into).transpose()
    }

    pub async fn mark_processing(&self, shop_id: Uuid, webhook_event_id: Uuid) -> Result<()> {
        self.update_status(
            shop_id,
            webhook_event_id,
            WebhookStatus::Processing,
            None,
            None,
        )
        .await
    }

    pub async fn mark_processed(
        &self,
        shop_id: Uuid,
        webhook_event_id: Uuid,
        processed_at: DateTime<Utc>,
    ) -> Result<()> {
        self.update_status(
            shop_id,
            webhook_event_id,
            WebhookStatus::Processed,
            Some(processed_at),
            None,
        )
        .await
    }

    pub async fn mark_failed(
        &self,
        shop_id: Uuid,
        webhook_event_id: Uuid,
        error_message: &str,
    ) -> Result<()> {
        self.update_status(
            shop_id,
            webhook_event_id,
            WebhookStatus::Failed,
            None,
            Some(error_message.to_owned()),
        )
        .await
    }

    async fn update_status(
        &self,
        shop_id: Uuid,
        webhook_event_id: Uuid,
        status: WebhookStatus,
        processed_at: Option<DateTime<Utc>>,
        error_message: Option<String>,
    ) -> Result<()> {
        sqlx::query(
            r#"
            UPDATE public.webhook_events
            SET
                status = $3::webhook_status,
                processed_at = COALESCE($4, processed_at),
                attempts = attempts + 1,
                error_message = $5,
                updated_at = now()
            WHERE shop_id = $1
              AND id = $2
            "#,
        )
        .bind(shop_id)
        .bind(webhook_event_id)
        .bind(status.as_str())
        .bind(processed_at)
        .bind(error_message)
        .execute(self.database.pool())
        .await?;

        Ok(())
    }
}

#[derive(Debug, FromRow)]
struct WebhookEventRow {
    id: Uuid,
    shop_id: Uuid,
    topic: String,
    webhook_id: Option<String>,
    status: String,
    headers: Value,
    payload: Value,
    received_at: DateTime<Utc>,
    processed_at: Option<DateTime<Utc>>,
    attempts: i32,
    error_message: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl TryFrom<WebhookEventRow> for WebhookEvent {
    type Error = anyhow::Error;

    fn try_from(value: WebhookEventRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: value.id,
            shop_id: value.shop_id,
            topic: value.topic,
            webhook_id: value.webhook_id,
            status: value
                .status
                .parse::<WebhookStatus>()
                .map_err(|error| anyhow!("invalid webhook status: {error}"))?,
            headers: value.headers,
            payload: value.payload,
            received_at: value.received_at,
            processed_at: value.processed_at,
            attempts: value.attempts,
            error_message: value.error_message,
            created_at: value.created_at,
            updated_at: value.updated_at,
        })
    }
}
