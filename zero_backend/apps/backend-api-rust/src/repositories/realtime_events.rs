use anyhow::Result;
use serde_json::Value;
use shared_db::DatabasePool;
use uuid::Uuid;

#[derive(Clone)]
pub struct RealtimeEventRepository {
    database: DatabasePool,
}

#[derive(Debug, Clone)]
pub struct CreateRealtimeEventRecord {
    pub shop_id: Uuid,
    pub conversation_id: Option<Uuid>,
    pub message_id: Option<Uuid>,
    pub source_table: String,
    pub operation: String,
    pub primary_channel: String,
    pub secondary_channel: Option<String>,
    pub payload: Value,
}

impl RealtimeEventRepository {
    pub fn new(database: DatabasePool) -> Self {
        Self { database }
    }

    pub async fn create(&self, record: &CreateRealtimeEventRecord) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO public.realtime_events (
                shop_id,
                conversation_id,
                message_id,
                source_table,
                operation,
                primary_channel,
                secondary_channel,
                payload
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(record.shop_id)
        .bind(record.conversation_id)
        .bind(record.message_id)
        .bind(&record.source_table)
        .bind(&record.operation)
        .bind(&record.primary_channel)
        .bind(&record.secondary_channel)
        .bind(&record.payload)
        .execute(self.database.pool())
        .await?;

        Ok(())
    }
}
