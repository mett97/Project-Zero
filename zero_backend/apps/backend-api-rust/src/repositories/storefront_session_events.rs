use anyhow::Result;
use serde_json::Value;
use shared_db::DatabasePool;
use uuid::Uuid;

#[derive(Clone)]
pub struct StorefrontSessionEventRepository {
    database: DatabasePool,
}

#[derive(Debug, Clone)]
pub struct CreateStorefrontSessionEventRecord {
    pub shop_id: Uuid,
    pub conversation_id: Option<Uuid>,
    pub customer_id: Option<Uuid>,
    pub product_id: Option<Uuid>,
    pub widget_session_token: String,
    pub event_type: String,
    pub page_url: Option<String>,
    pub referrer_url: Option<String>,
    pub search_query: Option<String>,
    pub variant_reference: Option<String>,
    pub event_payload: Value,
}

impl StorefrontSessionEventRepository {
    pub fn new(database: DatabasePool) -> Self {
        Self { database }
    }

    pub async fn create(&self, record: &CreateStorefrontSessionEventRecord) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO public.storefront_session_events (
                shop_id,
                conversation_id,
                customer_id,
                product_id,
                widget_session_token,
                event_type,
                page_url,
                referrer_url,
                search_query,
                variant_reference,
                event_payload
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            "#,
        )
        .bind(record.shop_id)
        .bind(record.conversation_id)
        .bind(record.customer_id)
        .bind(record.product_id)
        .bind(&record.widget_session_token)
        .bind(&record.event_type)
        .bind(&record.page_url)
        .bind(&record.referrer_url)
        .bind(&record.search_query)
        .bind(&record.variant_reference)
        .bind(&record.event_payload)
        .execute(self.database.pool())
        .await?;

        Ok(())
    }
}
