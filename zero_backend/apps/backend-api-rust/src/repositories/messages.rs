use anyhow::{anyhow, Result};
use chrono::{DateTime, Utc};
use serde_json::Value;
use shared_db::DatabasePool;
use shared_domain::{Message, MessageType, SenderType};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Clone)]
pub struct MessageRepository {
    database: DatabasePool,
}

#[derive(Debug, Clone)]
pub struct CreateMessageRecord {
    pub id: Option<Uuid>,
    pub shop_id: Uuid,
    pub conversation_id: Uuid,
    pub customer_id: Option<Uuid>,
    pub operator_id: Option<Uuid>,
    pub sender_type: SenderType,
    pub message_type: MessageType,
    pub body_text: Option<String>,
    pub payload: Value,
    pub metadata: Value,
    pub client_message_id: Option<Uuid>,
}

impl MessageRepository {
    pub fn new(database: DatabasePool) -> Self {
        Self { database }
    }

    pub async fn list_by_conversation(
        &self,
        shop_id: Uuid,
        conversation_id: Uuid,
        limit: i64,
    ) -> Result<Vec<Message>> {
        let rows = sqlx::query_as::<_, MessageRow>(
            r#"
            SELECT *
            FROM (
                SELECT
                    id,
                    shop_id,
                    conversation_id,
                    customer_id,
                    operator_id,
                    sender_type::text AS sender_type,
                    message_type::text AS message_type,
                    body_text,
                    payload,
                    metadata,
                    client_message_id,
                    sent_at,
                    edited_at,
                    deleted_at,
                    created_at,
                    updated_at
                FROM public.messages
                WHERE shop_id = $1
                  AND conversation_id = $2
                  AND deleted_at IS NULL
                ORDER BY sent_at DESC
                LIMIT $3
            ) recent_messages
            ORDER BY sent_at ASC
            "#,
        )
        .bind(shop_id)
        .bind(conversation_id)
        .bind(limit)
        .fetch_all(self.database.pool())
        .await?;

        rows.into_iter().map(TryInto::try_into).collect()
    }

    pub async fn create(&self, record: &CreateMessageRecord) -> Result<Message> {
        let row = sqlx::query_as::<_, MessageRow>(
            r#"
            INSERT INTO public.messages (
                id,
                shop_id,
                conversation_id,
                customer_id,
                operator_id,
                sender_type,
                message_type,
                body_text,
                payload,
                metadata,
                client_message_id
            )
            VALUES (
                COALESCE($1, gen_random_uuid()),
                $2,
                $3,
                $4,
                $5,
                $6::sender_type,
                $7::message_type,
                $8,
                $9,
                $10,
                $11
            )
            RETURNING
                id,
                shop_id,
                conversation_id,
                customer_id,
                operator_id,
                sender_type::text AS sender_type,
                message_type::text AS message_type,
                body_text,
                payload,
                metadata,
                client_message_id,
                sent_at,
                edited_at,
                deleted_at,
                created_at,
                updated_at
            "#,
        )
        .bind(record.id)
        .bind(record.shop_id)
        .bind(record.conversation_id)
        .bind(record.customer_id)
        .bind(record.operator_id)
        .bind(record.sender_type.as_str())
        .bind(record.message_type.as_str())
        .bind(&record.body_text)
        .bind(&record.payload)
        .bind(&record.metadata)
        .bind(record.client_message_id)
        .fetch_one(self.database.pool())
        .await?;

        row.try_into()
    }
}

#[derive(Debug, FromRow)]
struct MessageRow {
    id: Uuid,
    shop_id: Uuid,
    conversation_id: Uuid,
    customer_id: Option<Uuid>,
    operator_id: Option<Uuid>,
    sender_type: String,
    message_type: String,
    body_text: Option<String>,
    payload: Value,
    metadata: Value,
    client_message_id: Option<Uuid>,
    sent_at: DateTime<Utc>,
    edited_at: Option<DateTime<Utc>>,
    deleted_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl TryFrom<MessageRow> for Message {
    type Error = anyhow::Error;

    fn try_from(value: MessageRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: value.id,
            shop_id: value.shop_id,
            conversation_id: value.conversation_id,
            customer_id: value.customer_id,
            operator_id: value.operator_id,
            sender_type: value
                .sender_type
                .parse::<SenderType>()
                .map_err(|error| anyhow!("invalid sender type: {error}"))?,
            message_type: value
                .message_type
                .parse::<MessageType>()
                .map_err(|error| anyhow!("invalid message type: {error}"))?,
            body_text: value.body_text,
            payload: value.payload,
            metadata: value.metadata,
            client_message_id: value.client_message_id,
            sent_at: value.sent_at,
            edited_at: value.edited_at,
            deleted_at: value.deleted_at,
            created_at: value.created_at,
            updated_at: value.updated_at,
        })
    }
}
