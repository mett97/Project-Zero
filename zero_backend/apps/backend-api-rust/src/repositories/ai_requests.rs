use anyhow::{anyhow, Result};
use chrono::{DateTime, Utc};
use serde_json::Value;
use shared_db::DatabasePool;
use shared_domain::{AiRequest, AiRequestStatus};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Clone)]
pub struct AiRequestRepository {
    database: DatabasePool,
}

#[derive(Debug, Clone)]
pub struct NewAiRequestRecord {
    pub shop_id: Uuid,
    pub conversation_id: Option<Uuid>,
    pub message_id: Option<Uuid>,
    pub customer_id: Option<Uuid>,
    pub requested_by_operator_id: Option<Uuid>,
    pub service_name: String,
    pub request_type: String,
    pub status: AiRequestStatus,
    pub model_name: Option<String>,
    pub idempotency_key: Option<String>,
    pub input_payload: Value,
    pub output_payload: Value,
    pub error_payload: Value,
    pub error_message: Option<String>,
    pub latency_ms: Option<i32>,
    pub completed_at: Option<DateTime<Utc>>,
}

impl AiRequestRepository {
    pub fn new(database: DatabasePool) -> Self {
        Self { database }
    }

    pub async fn create(&self, record: &NewAiRequestRecord) -> Result<AiRequest> {
        let row = sqlx::query_as::<_, AiRequestRow>(
            r#"
            INSERT INTO public.ai_requests (
                shop_id,
                conversation_id,
                message_id,
                customer_id,
                requested_by_operator_id,
                service_name,
                request_type,
                status,
                model_name,
                idempotency_key,
                input_payload,
                output_payload,
                error_payload,
                error_message,
                latency_ms,
                completed_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8::ai_request_status, $9, $10, $11, $12, $13, $14, $15, $16)
            RETURNING
                id,
                shop_id,
                conversation_id,
                message_id,
                customer_id,
                requested_by_operator_id,
                service_name,
                request_type,
                status::text AS status,
                model_name,
                idempotency_key,
                input_payload,
                output_payload,
                error_payload,
                error_message,
                latency_ms,
                created_at,
                updated_at,
                completed_at
            "#,
        )
        .bind(record.shop_id)
        .bind(record.conversation_id)
        .bind(record.message_id)
        .bind(record.customer_id)
        .bind(record.requested_by_operator_id)
        .bind(&record.service_name)
        .bind(&record.request_type)
        .bind(record.status.as_str())
        .bind(&record.model_name)
        .bind(&record.idempotency_key)
        .bind(&record.input_payload)
        .bind(&record.output_payload)
        .bind(&record.error_payload)
        .bind(&record.error_message)
        .bind(record.latency_ms)
        .bind(record.completed_at)
        .fetch_one(self.database.pool())
        .await?;

        row.try_into()
    }

    pub async fn find_by_id(
        &self,
        shop_id: Uuid,
        ai_request_id: Uuid,
    ) -> Result<Option<AiRequest>> {
        let row = sqlx::query_as::<_, AiRequestRow>(
            r#"
            SELECT
                id,
                shop_id,
                conversation_id,
                message_id,
                customer_id,
                requested_by_operator_id,
                service_name,
                request_type,
                status::text AS status,
                model_name,
                idempotency_key,
                input_payload,
                output_payload,
                error_payload,
                error_message,
                latency_ms,
                created_at,
                updated_at,
                completed_at
            FROM public.ai_requests
            WHERE shop_id = $1
              AND id = $2
            "#,
        )
        .bind(shop_id)
        .bind(ai_request_id)
        .fetch_optional(self.database.pool())
        .await?;

        row.map(TryInto::try_into).transpose()
    }

    pub async fn mark_processing(
        &self,
        shop_id: Uuid,
        ai_request_id: Uuid,
    ) -> Result<Option<AiRequest>> {
        self.update_status(
            shop_id,
            ai_request_id,
            AiRequestStatus::Processing,
            None,
            None,
            Some(&serde_json::json!({})),
            None,
            None,
        )
        .await
    }

    pub async fn mark_succeeded(
        &self,
        shop_id: Uuid,
        ai_request_id: Uuid,
        output_payload: &Value,
        model_name: Option<&str>,
        latency_ms: Option<i32>,
    ) -> Result<Option<AiRequest>> {
        self.update_status(
            shop_id,
            ai_request_id,
            AiRequestStatus::Succeeded,
            Some(output_payload),
            model_name,
            Some(&serde_json::json!({})),
            None,
            latency_ms,
        )
        .await
    }

    pub async fn mark_failed(
        &self,
        shop_id: Uuid,
        ai_request_id: Uuid,
        error_message: &str,
        error_payload: &Value,
        latency_ms: Option<i32>,
    ) -> Result<Option<AiRequest>> {
        self.update_status(
            shop_id,
            ai_request_id,
            AiRequestStatus::Failed,
            Some(&serde_json::json!({})),
            None,
            Some(error_payload),
            Some(error_message),
            latency_ms,
        )
        .await
    }

    pub async fn list_by_conversation(
        &self,
        shop_id: Uuid,
        conversation_id: Uuid,
        limit: i64,
    ) -> Result<Vec<AiRequest>> {
        let rows = sqlx::query_as::<_, AiRequestRow>(
            r#"
            SELECT
                id,
                shop_id,
                conversation_id,
                message_id,
                customer_id,
                requested_by_operator_id,
                service_name,
                request_type,
                status::text AS status,
                model_name,
                idempotency_key,
                input_payload,
                output_payload,
                error_payload,
                error_message,
                latency_ms,
                created_at,
                updated_at,
                completed_at
            FROM public.ai_requests
            WHERE shop_id = $1
              AND conversation_id = $2
            ORDER BY created_at DESC
            LIMIT $3
            "#,
        )
        .bind(shop_id)
        .bind(conversation_id)
        .bind(limit)
        .fetch_all(self.database.pool())
        .await?;

        rows.into_iter().map(TryInto::try_into).collect()
    }

    async fn update_status(
        &self,
        shop_id: Uuid,
        ai_request_id: Uuid,
        status: AiRequestStatus,
        output_payload: Option<&Value>,
        model_name: Option<&str>,
        error_payload: Option<&Value>,
        error_message: Option<&str>,
        latency_ms: Option<i32>,
    ) -> Result<Option<AiRequest>> {
        let row = sqlx::query_as::<_, AiRequestRow>(
            r#"
            UPDATE public.ai_requests
            SET
                status = $3::ai_request_status,
                output_payload = COALESCE($4, output_payload),
                model_name = COALESCE($5, model_name),
                error_payload = COALESCE($6, error_payload),
                error_message = $7,
                latency_ms = COALESCE($8, latency_ms),
                completed_at = CASE
                    WHEN $3::ai_request_status IN (
                        'succeeded'::ai_request_status,
                        'failed'::ai_request_status,
                        'cancelled'::ai_request_status
                    ) THEN now()
                    ELSE completed_at
                END,
                updated_at = now()
            WHERE shop_id = $1
              AND id = $2
            RETURNING
                id,
                shop_id,
                conversation_id,
                message_id,
                customer_id,
                requested_by_operator_id,
                service_name,
                request_type,
                status::text AS status,
                model_name,
                idempotency_key,
                input_payload,
                output_payload,
                error_payload,
                error_message,
                latency_ms,
                created_at,
                updated_at,
                completed_at
            "#,
        )
        .bind(shop_id)
        .bind(ai_request_id)
        .bind(status.as_str())
        .bind(output_payload)
        .bind(model_name)
        .bind(error_payload)
        .bind(error_message)
        .bind(latency_ms)
        .fetch_optional(self.database.pool())
        .await?;

        row.map(TryInto::try_into).transpose()
    }
}

#[derive(Debug, FromRow)]
struct AiRequestRow {
    id: Uuid,
    shop_id: Uuid,
    conversation_id: Option<Uuid>,
    message_id: Option<Uuid>,
    customer_id: Option<Uuid>,
    requested_by_operator_id: Option<Uuid>,
    service_name: String,
    request_type: String,
    status: String,
    model_name: Option<String>,
    idempotency_key: Option<String>,
    input_payload: Value,
    output_payload: Value,
    error_payload: Value,
    error_message: Option<String>,
    latency_ms: Option<i32>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    completed_at: Option<DateTime<Utc>>,
}

impl TryFrom<AiRequestRow> for AiRequest {
    type Error = anyhow::Error;

    fn try_from(value: AiRequestRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: value.id,
            shop_id: value.shop_id,
            conversation_id: value.conversation_id,
            message_id: value.message_id,
            customer_id: value.customer_id,
            requested_by_operator_id: value.requested_by_operator_id,
            service_name: value.service_name,
            request_type: value.request_type,
            status: value
                .status
                .parse::<AiRequestStatus>()
                .map_err(|error| anyhow!("invalid ai request status: {error}"))?,
            model_name: value.model_name,
            idempotency_key: value.idempotency_key,
            input_payload: value.input_payload,
            output_payload: value.output_payload,
            error_payload: value.error_payload,
            error_message: value.error_message,
            latency_ms: value.latency_ms,
            created_at: value.created_at,
            updated_at: value.updated_at,
            completed_at: value.completed_at,
        })
    }
}
