use anyhow::Result;
use chrono::{DateTime, Utc};
use serde_json::Value;
use shared_db::DatabasePool;
use shared_domain::Customer;
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Clone)]
pub struct CustomerRepository {
    database: DatabasePool,
}

#[derive(Debug, Clone)]
pub struct UpsertCustomerRecord {
    pub shop_id: Uuid,
    pub shopify_customer_id: String,
    pub email: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub phone: Option<String>,
    pub accepts_marketing: bool,
    pub tags: Vec<String>,
    pub order_count: i32,
    pub total_spent_amount: Option<f64>,
    pub total_spent_currency_code: Option<String>,
    pub default_address: Value,
    pub customer_payload: Value,
    pub last_seen_at: Option<DateTime<Utc>>,
    pub shopify_updated_at: Option<DateTime<Utc>>,
}

impl CustomerRepository {
    pub fn new(database: DatabasePool) -> Self {
        Self { database }
    }

    pub async fn find_by_id(&self, shop_id: Uuid, customer_id: Uuid) -> Result<Option<Customer>> {
        let row = sqlx::query_as::<_, CustomerRow>(
            r#"
            SELECT
                id,
                shop_id,
                shopify_customer_id,
                email,
                first_name,
                last_name,
                phone,
                accepts_marketing,
                tags,
                order_count,
                total_spent_amount::double precision AS total_spent_amount,
                total_spent_currency_code,
                default_address,
                customer_payload,
                last_seen_at,
                shopify_updated_at,
                deleted_at,
                created_at,
                updated_at
            FROM public.customers
            WHERE shop_id = $1
              AND id = $2
            "#,
        )
        .bind(shop_id)
        .bind(customer_id)
        .fetch_optional(self.database.pool())
        .await?;

        Ok(row.map(Into::into))
    }

    pub async fn find_by_shopify_id(
        &self,
        shop_id: Uuid,
        shopify_customer_id: &str,
    ) -> Result<Option<Customer>> {
        let row = sqlx::query_as::<_, CustomerRow>(
            r#"
            SELECT
                id,
                shop_id,
                shopify_customer_id,
                email,
                first_name,
                last_name,
                phone,
                accepts_marketing,
                tags,
                order_count,
                total_spent_amount::double precision AS total_spent_amount,
                total_spent_currency_code,
                default_address,
                customer_payload,
                last_seen_at,
                shopify_updated_at,
                deleted_at,
                created_at,
                updated_at
            FROM public.customers
            WHERE shop_id = $1
              AND shopify_customer_id = $2
            "#,
        )
        .bind(shop_id)
        .bind(shopify_customer_id)
        .fetch_optional(self.database.pool())
        .await?;

        Ok(row.map(Into::into))
    }

    pub async fn list_by_shop(&self, shop_id: Uuid, limit: i64) -> Result<Vec<Customer>> {
        let rows = sqlx::query_as::<_, CustomerRow>(
            r#"
            SELECT
                id,
                shop_id,
                shopify_customer_id,
                email,
                first_name,
                last_name,
                phone,
                accepts_marketing,
                tags,
                order_count,
                total_spent_amount::double precision AS total_spent_amount,
                total_spent_currency_code,
                default_address,
                customer_payload,
                last_seen_at,
                shopify_updated_at,
                deleted_at,
                created_at,
                updated_at
            FROM public.customers
            WHERE shop_id = $1
              AND deleted_at IS NULL
            ORDER BY updated_at DESC
            LIMIT $2
            "#,
        )
        .bind(shop_id)
        .bind(limit)
        .fetch_all(self.database.pool())
        .await?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    pub async fn upsert(&self, record: &UpsertCustomerRecord) -> Result<Customer> {
        let row = sqlx::query_as::<_, CustomerRow>(
            r#"
            INSERT INTO public.customers (
                shop_id,
                shopify_customer_id,
                email,
                first_name,
                last_name,
                phone,
                accepts_marketing,
                tags,
                order_count,
                total_spent_amount,
                total_spent_currency_code,
                default_address,
                customer_payload,
                last_seen_at,
                shopify_updated_at,
                deleted_at
            )
            VALUES (
                $1,
                $2,
                $3,
                $4,
                $5,
                $6,
                $7,
                $8,
                $9,
                $10,
                $11,
                $12,
                $13,
                $14,
                $15,
                NULL
            )
            ON CONFLICT (shop_id, shopify_customer_id) DO UPDATE
            SET
                email = EXCLUDED.email,
                first_name = EXCLUDED.first_name,
                last_name = EXCLUDED.last_name,
                phone = EXCLUDED.phone,
                accepts_marketing = EXCLUDED.accepts_marketing,
                tags = EXCLUDED.tags,
                order_count = EXCLUDED.order_count,
                total_spent_amount = EXCLUDED.total_spent_amount,
                total_spent_currency_code = EXCLUDED.total_spent_currency_code,
                default_address = EXCLUDED.default_address,
                customer_payload = EXCLUDED.customer_payload,
                last_seen_at = EXCLUDED.last_seen_at,
                shopify_updated_at = EXCLUDED.shopify_updated_at,
                deleted_at = NULL,
                updated_at = now()
            RETURNING
                id,
                shop_id,
                shopify_customer_id,
                email,
                first_name,
                last_name,
                phone,
                accepts_marketing,
                tags,
                order_count,
                total_spent_amount::double precision AS total_spent_amount,
                total_spent_currency_code,
                default_address,
                customer_payload,
                last_seen_at,
                shopify_updated_at,
                deleted_at,
                created_at,
                updated_at
            "#,
        )
        .bind(record.shop_id)
        .bind(&record.shopify_customer_id)
        .bind(&record.email)
        .bind(&record.first_name)
        .bind(&record.last_name)
        .bind(&record.phone)
        .bind(record.accepts_marketing)
        .bind(&record.tags)
        .bind(record.order_count)
        .bind(record.total_spent_amount)
        .bind(&record.total_spent_currency_code)
        .bind(&record.default_address)
        .bind(&record.customer_payload)
        .bind(record.last_seen_at)
        .bind(record.shopify_updated_at)
        .fetch_one(self.database.pool())
        .await?;

        Ok(row.into())
    }
}

#[derive(Debug, FromRow)]
struct CustomerRow {
    id: Uuid,
    shop_id: Uuid,
    shopify_customer_id: String,
    email: Option<String>,
    first_name: Option<String>,
    last_name: Option<String>,
    phone: Option<String>,
    accepts_marketing: bool,
    tags: Vec<String>,
    order_count: i32,
    total_spent_amount: Option<f64>,
    total_spent_currency_code: Option<String>,
    default_address: Value,
    customer_payload: Value,
    last_seen_at: Option<DateTime<Utc>>,
    shopify_updated_at: Option<DateTime<Utc>>,
    deleted_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<CustomerRow> for Customer {
    fn from(value: CustomerRow) -> Self {
        Self {
            id: value.id,
            shop_id: value.shop_id,
            shopify_customer_id: value.shopify_customer_id,
            email: value.email,
            first_name: value.first_name,
            last_name: value.last_name,
            phone: value.phone,
            accepts_marketing: value.accepts_marketing,
            tags: value.tags,
            order_count: value.order_count,
            total_spent_amount: value.total_spent_amount,
            total_spent_currency_code: value.total_spent_currency_code,
            default_address: value.default_address,
            customer_payload: value.customer_payload,
            last_seen_at: value.last_seen_at,
            shopify_updated_at: value.shopify_updated_at,
            deleted_at: value.deleted_at,
            created_at: value.created_at,
            updated_at: value.updated_at,
        }
    }
}
