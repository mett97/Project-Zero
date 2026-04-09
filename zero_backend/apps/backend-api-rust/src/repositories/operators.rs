use anyhow::Result;
use chrono::{DateTime, Utc};
use shared_db::DatabasePool;
use shared_domain::Operator;
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Clone)]
pub struct OperatorRepository {
    database: DatabasePool,
}

#[derive(Debug, Clone)]
pub struct UpsertEmbeddedOperatorRecord {
    pub shop_id: Uuid,
    pub email: String,
    pub full_name: Option<String>,
    pub role_name: String,
    pub last_seen_at: Option<DateTime<Utc>>,
}

impl OperatorRepository {
    pub fn new(database: DatabasePool) -> Self {
        Self { database }
    }

    pub async fn find_default_by_shop(
        &self,
        shop_id: Uuid,
        shop_email: Option<&str>,
    ) -> Result<Option<Operator>> {
        let row = sqlx::query_as::<_, OperatorRow>(
            r#"
            SELECT
                id,
                shop_id,
                supabase_user_id,
                email,
                full_name,
                role_name,
                is_active,
                last_seen_at,
                created_at,
                updated_at
            FROM public.operators
            WHERE shop_id = $1
              AND is_active = TRUE
            ORDER BY
                CASE
                    WHEN $2::text IS NOT NULL AND lower(email) = lower($2::text) THEN 0
                    WHEN lower(role_name) IN ('owner', 'admin') THEN 1
                    ELSE 2
                END,
                last_seen_at DESC NULLS LAST,
                updated_at DESC,
                created_at ASC
            LIMIT 1
            "#,
        )
        .bind(shop_id)
        .bind(shop_email)
        .fetch_optional(self.database.pool())
        .await?;

        Ok(row.map(Into::into))
    }

    pub async fn upsert_embedded_operator(
        &self,
        record: &UpsertEmbeddedOperatorRecord,
    ) -> Result<Operator> {
        let row = sqlx::query_as::<_, OperatorRow>(
            r#"
            INSERT INTO public.operators (
                shop_id,
                supabase_user_id,
                email,
                full_name,
                role_name,
                is_active,
                last_seen_at
            )
            VALUES ($1, NULL, $2, $3, $4, TRUE, $5)
            ON CONFLICT (shop_id, email) DO UPDATE
            SET
                full_name = COALESCE(public.operators.full_name, EXCLUDED.full_name),
                role_name = COALESCE(NULLIF(public.operators.role_name, ''), EXCLUDED.role_name),
                is_active = TRUE,
                last_seen_at = COALESCE(EXCLUDED.last_seen_at, public.operators.last_seen_at, now()),
                updated_at = now()
            RETURNING
                id,
                shop_id,
                supabase_user_id,
                email,
                full_name,
                role_name,
                is_active,
                last_seen_at,
                created_at,
                updated_at
            "#,
        )
        .bind(record.shop_id)
        .bind(&record.email)
        .bind(&record.full_name)
        .bind(&record.role_name)
        .bind(record.last_seen_at)
        .fetch_one(self.database.pool())
        .await?;

        Ok(row.into())
    }
}

#[derive(Debug, Clone, FromRow)]
struct OperatorRow {
    id: Uuid,
    shop_id: Uuid,
    supabase_user_id: Option<Uuid>,
    email: String,
    full_name: Option<String>,
    role_name: String,
    is_active: bool,
    last_seen_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<OperatorRow> for Operator {
    fn from(value: OperatorRow) -> Self {
        Self {
            id: value.id,
            shop_id: value.shop_id,
            supabase_user_id: value.supabase_user_id,
            email: value.email,
            full_name: value.full_name,
            role_name: value.role_name,
            is_active: value.is_active,
            last_seen_at: value.last_seen_at,
            created_at: value.created_at,
            updated_at: value.updated_at,
        }
    }
}
