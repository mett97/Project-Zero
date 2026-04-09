use anyhow::{anyhow, Result};
use chrono::{DateTime, Utc};
use serde_json::Value;
use shared_db::DatabasePool;
use shared_domain::{Shop, ShopStatus};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Clone)]
pub struct ShopRepository {
    database: DatabasePool,
}

#[derive(Debug, Clone)]
pub struct UpsertShopInstallationRecord {
    pub shop_domain: String,
    pub shopify_shop_id: Option<String>,
    pub shop_name: Option<String>,
    pub shop_email: Option<String>,
    pub shop_owner_name: Option<String>,
    pub timezone: Option<String>,
    pub currency_code: Option<String>,
    pub locale: Option<String>,
    pub shopify_plan_name: Option<String>,
    pub access_token_encrypted: String,
    pub scopes: Vec<String>,
    pub installation_payload: Value,
    pub settings: Value,
    pub installed_at: DateTime<Utc>,
}

impl ShopRepository {
    pub fn new(database: DatabasePool) -> Self {
        Self { database }
    }

    pub async fn find_by_id(&self, shop_id: Uuid) -> Result<Option<Shop>> {
        let row = sqlx::query_as::<_, ShopRow>(
            r#"
            SELECT
                id,
                shop_domain,
                shopify_shop_id,
                status::text AS status,
                shop_name,
                shop_email,
                shop_owner_name,
                timezone,
                currency_code,
                locale,
                shopify_plan_name,
                access_token_encrypted,
                scopes,
                installation_payload,
                settings,
                installed_at,
                uninstalled_at,
                last_catalog_sync_at,
                last_customer_sync_at,
                created_at,
                updated_at
            FROM public.shops
            WHERE id = $1
            "#,
        )
        .bind(shop_id)
        .fetch_optional(self.database.pool())
        .await?;

        row.map(TryInto::try_into).transpose()
    }

    pub async fn find_by_domain(&self, shop_domain: &str) -> Result<Option<Shop>> {
        let row = sqlx::query_as::<_, ShopRow>(
            r#"
            SELECT
                id,
                shop_domain,
                shopify_shop_id,
                status::text AS status,
                shop_name,
                shop_email,
                shop_owner_name,
                timezone,
                currency_code,
                locale,
                shopify_plan_name,
                access_token_encrypted,
                scopes,
                installation_payload,
                settings,
                installed_at,
                uninstalled_at,
                last_catalog_sync_at,
                last_customer_sync_at,
                created_at,
                updated_at
            FROM public.shops
            WHERE shop_domain = $1
            "#,
        )
        .bind(shop_domain)
        .fetch_optional(self.database.pool())
        .await?;

        row.map(TryInto::try_into).transpose()
    }

    pub async fn upsert_installation(&self, record: &UpsertShopInstallationRecord) -> Result<Shop> {
        let row = sqlx::query_as::<_, ShopRow>(
            r#"
            INSERT INTO public.shops (
                shop_domain,
                shopify_shop_id,
                status,
                shop_name,
                shop_email,
                shop_owner_name,
                timezone,
                currency_code,
                locale,
                shopify_plan_name,
                access_token_encrypted,
                scopes,
                installation_payload,
                settings,
                installed_at,
                uninstalled_at
            )
            VALUES (
                $1,
                $2,
                'active'::shop_status,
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
                NULL
            )
            ON CONFLICT (shop_domain) DO UPDATE
            SET
                shopify_shop_id = COALESCE(EXCLUDED.shopify_shop_id, public.shops.shopify_shop_id),
                status = 'active'::shop_status,
                shop_name = COALESCE(EXCLUDED.shop_name, public.shops.shop_name),
                shop_email = COALESCE(EXCLUDED.shop_email, public.shops.shop_email),
                shop_owner_name = COALESCE(EXCLUDED.shop_owner_name, public.shops.shop_owner_name),
                timezone = COALESCE(EXCLUDED.timezone, public.shops.timezone),
                currency_code = COALESCE(EXCLUDED.currency_code, public.shops.currency_code),
                locale = COALESCE(EXCLUDED.locale, public.shops.locale),
                shopify_plan_name = COALESCE(EXCLUDED.shopify_plan_name, public.shops.shopify_plan_name),
                access_token_encrypted = EXCLUDED.access_token_encrypted,
                scopes = EXCLUDED.scopes,
                installation_payload = EXCLUDED.installation_payload,
                settings = EXCLUDED.settings,
                installed_at = EXCLUDED.installed_at,
                uninstalled_at = NULL,
                updated_at = now()
            RETURNING
                id,
                shop_domain,
                shopify_shop_id,
                status::text AS status,
                shop_name,
                shop_email,
                shop_owner_name,
                timezone,
                currency_code,
                locale,
                shopify_plan_name,
                access_token_encrypted,
                scopes,
                installation_payload,
                settings,
                installed_at,
                uninstalled_at,
                last_catalog_sync_at,
                last_customer_sync_at,
                created_at,
                updated_at
            "#,
        )
        .bind(&record.shop_domain)
        .bind(&record.shopify_shop_id)
        .bind(&record.shop_name)
        .bind(&record.shop_email)
        .bind(&record.shop_owner_name)
        .bind(&record.timezone)
        .bind(&record.currency_code)
        .bind(&record.locale)
        .bind(&record.shopify_plan_name)
        .bind(&record.access_token_encrypted)
        .bind(&record.scopes)
        .bind(&record.installation_payload)
        .bind(&record.settings)
        .bind(record.installed_at)
        .fetch_one(self.database.pool())
        .await?;

        row.try_into()
    }

    pub async fn mark_uninstalled(
        &self,
        shop_domain: &str,
        at: DateTime<Utc>,
    ) -> Result<Option<Shop>> {
        let row = sqlx::query_as::<_, ShopRow>(
            r#"
            UPDATE public.shops
            SET
                status = 'uninstalled'::shop_status,
                uninstalled_at = $2,
                updated_at = now()
            WHERE shop_domain = $1
            RETURNING
                id,
                shop_domain,
                shopify_shop_id,
                status::text AS status,
                shop_name,
                shop_email,
                shop_owner_name,
                timezone,
                currency_code,
                locale,
                shopify_plan_name,
                access_token_encrypted,
                scopes,
                installation_payload,
                settings,
                installed_at,
                uninstalled_at,
                last_catalog_sync_at,
                last_customer_sync_at,
                created_at,
                updated_at
            "#,
        )
        .bind(shop_domain)
        .bind(at)
        .fetch_optional(self.database.pool())
        .await?;

        row.map(TryInto::try_into).transpose()
    }

    pub async fn touch_catalog_sync_at(
        &self,
        shop_id: Uuid,
        at: DateTime<Utc>,
    ) -> Result<Option<Shop>> {
        self.touch_sync_timestamp(shop_id, "last_catalog_sync_at", at)
            .await
    }

    pub async fn touch_customer_sync_at(
        &self,
        shop_id: Uuid,
        at: DateTime<Utc>,
    ) -> Result<Option<Shop>> {
        self.touch_sync_timestamp(shop_id, "last_customer_sync_at", at)
            .await
    }

    async fn touch_sync_timestamp(
        &self,
        shop_id: Uuid,
        column_name: &str,
        at: DateTime<Utc>,
    ) -> Result<Option<Shop>> {
        let sql = format!(
            r#"
            UPDATE public.shops
            SET
                {column_name} = $2,
                updated_at = now()
            WHERE id = $1
            RETURNING
                id,
                shop_domain,
                shopify_shop_id,
                status::text AS status,
                shop_name,
                shop_email,
                shop_owner_name,
                timezone,
                currency_code,
                locale,
                shopify_plan_name,
                access_token_encrypted,
                scopes,
                installation_payload,
                settings,
                installed_at,
                uninstalled_at,
                last_catalog_sync_at,
                last_customer_sync_at,
                created_at,
                updated_at
            "#
        );

        let row = sqlx::query_as::<_, ShopRow>(&sql)
            .bind(shop_id)
            .bind(at)
            .fetch_optional(self.database.pool())
            .await?;

        row.map(TryInto::try_into).transpose()
    }
}

#[derive(Debug, FromRow)]
struct ShopRow {
    id: Uuid,
    shop_domain: String,
    shopify_shop_id: Option<String>,
    status: String,
    shop_name: Option<String>,
    shop_email: Option<String>,
    shop_owner_name: Option<String>,
    timezone: Option<String>,
    currency_code: Option<String>,
    locale: Option<String>,
    shopify_plan_name: Option<String>,
    access_token_encrypted: Option<String>,
    scopes: Vec<String>,
    installation_payload: Value,
    settings: Value,
    installed_at: DateTime<Utc>,
    uninstalled_at: Option<DateTime<Utc>>,
    last_catalog_sync_at: Option<DateTime<Utc>>,
    last_customer_sync_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl TryFrom<ShopRow> for Shop {
    type Error = anyhow::Error;

    fn try_from(value: ShopRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: value.id,
            shop_domain: value.shop_domain,
            shopify_shop_id: value.shopify_shop_id,
            status: value
                .status
                .parse::<ShopStatus>()
                .map_err(|error| anyhow!("invalid shop status: {error}"))?,
            shop_name: value.shop_name,
            shop_email: value.shop_email,
            shop_owner_name: value.shop_owner_name,
            timezone: value.timezone,
            currency_code: value.currency_code,
            locale: value.locale,
            shopify_plan_name: value.shopify_plan_name,
            access_token_encrypted: value.access_token_encrypted,
            scopes: value.scopes,
            installation_payload: value.installation_payload,
            settings: value.settings,
            installed_at: value.installed_at,
            uninstalled_at: value.uninstalled_at,
            last_catalog_sync_at: value.last_catalog_sync_at,
            last_customer_sync_at: value.last_customer_sync_at,
            created_at: value.created_at,
            updated_at: value.updated_at,
        })
    }
}
