use anyhow::{anyhow, Result};
use chrono::{DateTime, Utc};
use serde_json::Value;
use shared_db::DatabasePool;
use shared_domain::{Conversation, ConversationStatus};
use sqlx::{FromRow, Postgres, QueryBuilder};
use uuid::Uuid;

#[derive(Clone)]
pub struct ConversationRepository {
    database: DatabasePool,
}

#[derive(Debug, Clone)]
pub struct CreateConversationRecord {
    pub shop_id: Uuid,
    pub customer_id: Option<Uuid>,
    pub assigned_operator_id: Option<Uuid>,
    pub status: ConversationStatus,
    pub channel: String,
    pub subject: Option<String>,
    pub priority: i16,
    pub conversation_payload: Value,
}

#[derive(Debug, Clone)]
pub struct UpdateConversationRecord {
    pub shop_id: Uuid,
    pub conversation_id: Uuid,
    pub subject: Option<String>,
    pub priority: Option<i16>,
    pub payload_patch: Value,
}

impl ConversationRepository {
    pub fn new(database: DatabasePool) -> Self {
        Self { database }
    }

    pub async fn find_by_id(
        &self,
        shop_id: Uuid,
        conversation_id: Uuid,
    ) -> Result<Option<Conversation>> {
        let row = sqlx::query_as::<_, ConversationRow>(
            r#"
            SELECT
                id,
                shop_id,
                customer_id,
                assigned_operator_id,
                status::text AS status,
                channel,
                subject,
                last_message_preview,
                priority,
                unread_count_operator,
                unread_count_customer,
                last_message_at,
                last_customer_message_at,
                last_operator_message_at,
                conversation_payload,
                closed_at,
                archived_at,
                created_at,
                updated_at
            FROM public.conversations
            WHERE shop_id = $1
              AND id = $2
            "#,
        )
        .bind(shop_id)
        .bind(conversation_id)
        .fetch_optional(self.database.pool())
        .await?;

        row.map(TryInto::try_into).transpose()
    }

    pub async fn list_by_shop(
        &self,
        shop_id: Uuid,
        status: Option<&ConversationStatus>,
        assigned_operator_id: Option<Uuid>,
        customer_id: Option<Uuid>,
        limit: i64,
    ) -> Result<Vec<Conversation>> {
        let mut builder = QueryBuilder::<Postgres>::new(
            r#"
            SELECT
                id,
                shop_id,
                customer_id,
                assigned_operator_id,
                status::text AS status,
                channel,
                subject,
                last_message_preview,
                priority,
                unread_count_operator,
                unread_count_customer,
                last_message_at,
                last_customer_message_at,
                last_operator_message_at,
                conversation_payload,
                closed_at,
                archived_at,
                created_at,
                updated_at
            FROM public.conversations
            WHERE shop_id = "#,
        );

        builder.push_bind(shop_id);
        builder.push(" AND archived_at IS NULL");

        if let Some(status) = status {
            builder.push(" AND status = ");
            builder.push_bind(status.as_str());
            builder.push("::conversation_status");
        }

        if let Some(assigned_operator_id) = assigned_operator_id {
            builder.push(" AND assigned_operator_id = ");
            builder.push_bind(assigned_operator_id);
        }

        if let Some(customer_id) = customer_id {
            builder.push(" AND customer_id = ");
            builder.push_bind(customer_id);
        }

        builder.push(" ORDER BY last_message_at DESC LIMIT ");
        builder.push_bind(limit);

        let rows = builder
            .build_query_as::<ConversationRow>()
            .fetch_all(self.database.pool())
            .await?;

        rows.into_iter().map(TryInto::try_into).collect()
    }

    pub async fn create(&self, record: &CreateConversationRecord) -> Result<Conversation> {
        let row = sqlx::query_as::<_, ConversationRow>(
            r#"
            INSERT INTO public.conversations (
                shop_id,
                customer_id,
                assigned_operator_id,
                status,
                channel,
                subject,
                priority,
                conversation_payload,
                last_message_at
            )
            VALUES ($1, $2, $3, $4::conversation_status, $5, $6, $7, $8, now())
            RETURNING
                id,
                shop_id,
                customer_id,
                assigned_operator_id,
                status::text AS status,
                channel,
                subject,
                last_message_preview,
                priority,
                unread_count_operator,
                unread_count_customer,
                last_message_at,
                last_customer_message_at,
                last_operator_message_at,
                conversation_payload,
                closed_at,
                archived_at,
                created_at,
                updated_at
            "#,
        )
        .bind(record.shop_id)
        .bind(record.customer_id)
        .bind(record.assigned_operator_id)
        .bind(record.status.as_str())
        .bind(&record.channel)
        .bind(&record.subject)
        .bind(record.priority)
        .bind(&record.conversation_payload)
        .fetch_one(self.database.pool())
        .await?;

        row.try_into()
    }

    pub async fn update(&self, record: &UpdateConversationRecord) -> Result<Option<Conversation>> {
        let row = sqlx::query_as::<_, ConversationRow>(
            r#"
            UPDATE public.conversations
            SET
                subject = COALESCE($3, subject),
                priority = COALESCE($4, priority),
                conversation_payload = conversation_payload || $5,
                updated_at = now()
            WHERE shop_id = $1
              AND id = $2
            RETURNING
                id,
                shop_id,
                customer_id,
                assigned_operator_id,
                status::text AS status,
                channel,
                subject,
                last_message_preview,
                priority,
                unread_count_operator,
                unread_count_customer,
                last_message_at,
                last_customer_message_at,
                last_operator_message_at,
                conversation_payload,
                closed_at,
                archived_at,
                created_at,
                updated_at
            "#,
        )
        .bind(record.shop_id)
        .bind(record.conversation_id)
        .bind(&record.subject)
        .bind(record.priority)
        .bind(&record.payload_patch)
        .fetch_optional(self.database.pool())
        .await?;

        row.map(TryInto::try_into).transpose()
    }

    pub async fn assign(
        &self,
        shop_id: Uuid,
        conversation_id: Uuid,
        operator_id: Uuid,
    ) -> Result<Option<Conversation>> {
        self.update_assignment_and_status(
            shop_id,
            conversation_id,
            Some(operator_id),
            ConversationStatus::Assigned,
            None,
        )
        .await
    }

    pub async fn close(
        &self,
        shop_id: Uuid,
        conversation_id: Uuid,
    ) -> Result<Option<Conversation>> {
        self.update_assignment_and_status(
            shop_id,
            conversation_id,
            None,
            ConversationStatus::Closed,
            Some(Utc::now()),
        )
        .await
    }

    pub async fn reopen(
        &self,
        shop_id: Uuid,
        conversation_id: Uuid,
    ) -> Result<Option<Conversation>> {
        let conversation = self.find_by_id(shop_id, conversation_id).await?;
        let Some(conversation) = conversation else {
            return Ok(None);
        };

        let reopened_status = if conversation.assigned_operator_id.is_some() {
            ConversationStatus::Assigned
        } else {
            ConversationStatus::Waiting
        };

        self.update_assignment_and_status(
            shop_id,
            conversation_id,
            conversation.assigned_operator_id,
            reopened_status,
            None,
        )
        .await
    }

    pub async fn mark_operator_read(
        &self,
        shop_id: Uuid,
        conversation_id: Uuid,
        operator_id: Uuid,
        read_at: DateTime<Utc>,
        last_read_message_id: Option<Uuid>,
    ) -> Result<Option<Conversation>> {
        self.mark_read(
            shop_id,
            conversation_id,
            "unread_count_operator",
            serde_json::json!({
                "operator_last_read_at": read_at,
                "operator_last_read_by": operator_id,
                "last_read_message_id": last_read_message_id,
            }),
        )
        .await
    }

    pub async fn mark_customer_read(
        &self,
        shop_id: Uuid,
        conversation_id: Uuid,
        read_at: DateTime<Utc>,
        last_read_message_id: Option<Uuid>,
    ) -> Result<Option<Conversation>> {
        self.mark_read(
            shop_id,
            conversation_id,
            "unread_count_customer",
            serde_json::json!({
                "customer_last_read_at": read_at,
                "last_read_message_id": last_read_message_id,
            }),
        )
        .await
    }

    pub async fn attach_customer_matches(
        &self,
        shop_id: Uuid,
        customer_id: Uuid,
        email: Option<&str>,
        phone: Option<&str>,
    ) -> Result<u64> {
        let result = sqlx::query(
            r#"
            UPDATE public.conversations
            SET
                customer_id = $2,
                updated_at = now()
            WHERE shop_id = $1
              AND customer_id IS NULL
              AND (
                    ($3 IS NOT NULL AND (
                        lower(conversation_payload ->> 'customer_email') = lower($3)
                        OR lower(conversation_payload ->> 'email') = lower($3)
                    ))
                    OR
                    ($4 IS NOT NULL AND (
                        conversation_payload ->> 'customer_phone' = $4
                        OR conversation_payload ->> 'phone' = $4
                    ))
                  )
            "#,
        )
        .bind(shop_id)
        .bind(customer_id)
        .bind(email)
        .bind(phone)
        .execute(self.database.pool())
        .await?;

        Ok(result.rows_affected())
    }

    async fn mark_read(
        &self,
        shop_id: Uuid,
        conversation_id: Uuid,
        unread_column: &str,
        payload_patch: Value,
    ) -> Result<Option<Conversation>> {
        let sql = format!(
            r#"
            UPDATE public.conversations
            SET
                {unread_column} = 0,
                conversation_payload = conversation_payload || $3,
                updated_at = now()
            WHERE shop_id = $1
              AND id = $2
            RETURNING
                id,
                shop_id,
                customer_id,
                assigned_operator_id,
                status::text AS status,
                channel,
                subject,
                last_message_preview,
                priority,
                unread_count_operator,
                unread_count_customer,
                last_message_at,
                last_customer_message_at,
                last_operator_message_at,
                conversation_payload,
                closed_at,
                archived_at,
                created_at,
                updated_at
            "#
        );

        let row = sqlx::query_as::<_, ConversationRow>(&sql)
            .bind(shop_id)
            .bind(conversation_id)
            .bind(payload_patch)
            .fetch_optional(self.database.pool())
            .await?;

        row.map(TryInto::try_into).transpose()
    }

    async fn update_assignment_and_status(
        &self,
        shop_id: Uuid,
        conversation_id: Uuid,
        assigned_operator_id: Option<Uuid>,
        status: ConversationStatus,
        closed_at: Option<DateTime<Utc>>,
    ) -> Result<Option<Conversation>> {
        let row = sqlx::query_as::<_, ConversationRow>(
            r#"
            UPDATE public.conversations
            SET
                assigned_operator_id = COALESCE($3, assigned_operator_id),
                status = $4::conversation_status,
                closed_at = $5,
                updated_at = now()
            WHERE shop_id = $1
              AND id = $2
            RETURNING
                id,
                shop_id,
                customer_id,
                assigned_operator_id,
                status::text AS status,
                channel,
                subject,
                last_message_preview,
                priority,
                unread_count_operator,
                unread_count_customer,
                last_message_at,
                last_customer_message_at,
                last_operator_message_at,
                conversation_payload,
                closed_at,
                archived_at,
                created_at,
                updated_at
            "#,
        )
        .bind(shop_id)
        .bind(conversation_id)
        .bind(assigned_operator_id)
        .bind(status.as_str())
        .bind(closed_at)
        .fetch_optional(self.database.pool())
        .await?;

        row.map(TryInto::try_into).transpose()
    }
}

#[derive(Debug, FromRow)]
struct ConversationRow {
    id: Uuid,
    shop_id: Uuid,
    customer_id: Option<Uuid>,
    assigned_operator_id: Option<Uuid>,
    status: String,
    channel: String,
    subject: Option<String>,
    last_message_preview: Option<String>,
    priority: i16,
    unread_count_operator: i32,
    unread_count_customer: i32,
    last_message_at: DateTime<Utc>,
    last_customer_message_at: Option<DateTime<Utc>>,
    last_operator_message_at: Option<DateTime<Utc>>,
    conversation_payload: Value,
    closed_at: Option<DateTime<Utc>>,
    archived_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl TryFrom<ConversationRow> for Conversation {
    type Error = anyhow::Error;

    fn try_from(value: ConversationRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: value.id,
            shop_id: value.shop_id,
            customer_id: value.customer_id,
            assigned_operator_id: value.assigned_operator_id,
            status: value
                .status
                .parse::<ConversationStatus>()
                .map_err(|error| anyhow!("invalid conversation status: {error}"))?,
            channel: value.channel,
            subject: value.subject,
            last_message_preview: value.last_message_preview,
            priority: value.priority,
            unread_count_operator: value.unread_count_operator,
            unread_count_customer: value.unread_count_customer,
            last_message_at: value.last_message_at,
            last_customer_message_at: value.last_customer_message_at,
            last_operator_message_at: value.last_operator_message_at,
            conversation_payload: value.conversation_payload,
            closed_at: value.closed_at,
            archived_at: value.archived_at,
            created_at: value.created_at,
            updated_at: value.updated_at,
        })
    }
}
