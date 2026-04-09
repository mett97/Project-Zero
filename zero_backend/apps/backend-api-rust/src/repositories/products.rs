use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use shared_db::DatabasePool;
use shared_domain::{Product, ProductCollection, ProductVariant};
use sqlx::{FromRow, Postgres, QueryBuilder};
use uuid::Uuid;

#[derive(Clone)]
pub struct ProductRepository {
    database: DatabasePool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ProductSort {
    Relevance,
    Newest,
    PriceAsc,
    PriceDesc,
}

#[derive(Debug, Clone)]
pub struct ProductSearchRecord {
    pub shop_id: Uuid,
    pub query: Option<String>,
    pub title: Option<String>,
    pub sku: Option<String>,
    pub category: Option<String>,
    pub collection_id: Option<Uuid>,
    pub collection_handle: Option<String>,
    pub min_price: Option<f64>,
    pub max_price: Option<f64>,
    pub available: Option<bool>,
    pub tag: Option<String>,
    pub metafield_key: Option<String>,
    pub metafield_value: Option<String>,
    pub sort: ProductSort,
    pub limit: i64,
    pub cursor: Option<ProductSearchCursor>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductSearchCursor {
    pub updated_at: Option<DateTime<Utc>>,
    pub price_min_amount: Option<f64>,
    pub product_id: Uuid,
}

#[derive(Debug, Clone)]
pub struct ProductCardSource {
    pub product_id: Uuid,
    pub shopify_product_id: String,
    pub handle: Option<String>,
    pub title: String,
    pub vendor: Option<String>,
    pub category: Option<String>,
    pub available_for_sale: bool,
    pub price_min_amount: Option<f64>,
    pub price_max_amount: Option<f64>,
    pub currency_code: Option<String>,
    pub image_url: Option<String>,
    pub online_store_url: Option<String>,
    pub variant_id: Option<Uuid>,
    pub shopify_variant_id: Option<String>,
    pub variant_title: Option<String>,
    pub variant_price_amount: Option<f64>,
    pub variant_available_for_sale: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct ProductEmbeddingCandidate {
    pub product_id: Uuid,
    pub shopify_product_id: String,
    pub source_text: String,
}

#[derive(Debug, Clone)]
pub struct UpsertProductRecord {
    pub shop_id: Uuid,
    pub shopify_product_id: String,
    pub handle: Option<String>,
    pub title: String,
    pub body_html: String,
    pub vendor: Option<String>,
    pub product_type: Option<String>,
    pub category: Option<String>,
    pub status: String,
    pub available_for_sale: bool,
    pub price_min_amount: Option<f64>,
    pub price_max_amount: Option<f64>,
    pub currency_code: Option<String>,
    pub image_url: Option<String>,
    pub online_store_url: Option<String>,
    pub tags: Vec<String>,
    pub metafields: Value,
    pub source_text: String,
    pub product_payload: Value,
    pub shopify_updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone)]
pub struct UpsertProductVariantRecord {
    pub shop_id: Uuid,
    pub product_id: Uuid,
    pub shopify_variant_id: String,
    pub title: String,
    pub sku: Option<String>,
    pub barcode: Option<String>,
    pub option_values: Value,
    pub price_amount: Option<f64>,
    pub compare_at_amount: Option<f64>,
    pub currency_code: Option<String>,
    pub available_for_sale: bool,
    pub inventory_quantity: Option<i32>,
    pub image_url: Option<String>,
    pub metafields: Value,
}

#[derive(Debug, Clone)]
pub struct UpsertProductCollectionRecord {
    pub shop_id: Uuid,
    pub shopify_collection_id: String,
    pub collection_type: String,
    pub handle: Option<String>,
    pub title: String,
    pub description_html: String,
    pub image_url: Option<String>,
    pub rules: Value,
    pub metafields: Value,
}

impl ProductRepository {
    pub fn new(database: DatabasePool) -> Self {
        Self { database }
    }

    pub async fn find_by_id(&self, shop_id: Uuid, product_id: Uuid) -> Result<Option<Product>> {
        let row = sqlx::query_as::<_, ProductRow>(
            r#"
            SELECT
                id,
                shop_id,
                shopify_product_id,
                handle,
                title,
                body_html,
                vendor,
                product_type,
                category,
                status,
                available_for_sale,
                price_min_amount::double precision AS price_min_amount,
                price_max_amount::double precision AS price_max_amount,
                currency_code,
                image_url,
                online_store_url,
                tags,
                metafields,
                source_text,
                product_payload,
                shopify_updated_at,
                archived_at,
                created_at,
                updated_at
            FROM public.products
            WHERE shop_id = $1
              AND id = $2
            "#,
        )
        .bind(shop_id)
        .bind(product_id)
        .fetch_optional(self.database.pool())
        .await?;

        Ok(row.map(Into::into))
    }

    pub async fn find_by_shopify_id(
        &self,
        shop_id: Uuid,
        shopify_product_id: &str,
    ) -> Result<Option<Product>> {
        let row = sqlx::query_as::<_, ProductRow>(
            r#"
            SELECT
                id,
                shop_id,
                shopify_product_id,
                handle,
                title,
                body_html,
                vendor,
                product_type,
                category,
                status,
                available_for_sale,
                price_min_amount::double precision AS price_min_amount,
                price_max_amount::double precision AS price_max_amount,
                currency_code,
                image_url,
                online_store_url,
                tags,
                metafields,
                source_text,
                product_payload,
                shopify_updated_at,
                archived_at,
                created_at,
                updated_at
            FROM public.products
            WHERE shop_id = $1
              AND shopify_product_id = $2
            "#,
        )
        .bind(shop_id)
        .bind(shopify_product_id)
        .fetch_optional(self.database.pool())
        .await?;

        Ok(row.map(Into::into))
    }

    pub async fn search(&self, filters: &ProductSearchRecord) -> Result<Vec<Product>> {
        let mut builder = QueryBuilder::<Postgres>::new(
            r#"
            SELECT DISTINCT
                p.id,
                p.shop_id,
                p.shopify_product_id,
                p.handle,
                p.title,
                p.body_html,
                p.vendor,
                p.product_type,
                p.category,
                p.status,
                p.available_for_sale,
                p.price_min_amount::double precision AS price_min_amount,
                p.price_max_amount::double precision AS price_max_amount,
                p.currency_code,
                p.image_url,
                p.online_store_url,
                p.tags,
                p.metafields,
                p.source_text,
                p.product_payload,
                p.shopify_updated_at,
                p.archived_at,
                p.created_at,
                p.updated_at
            FROM public.products p
            LEFT JOIN public.product_collection_links pcl
                ON pcl.shop_id = p.shop_id
               AND pcl.product_id = p.id
            LEFT JOIN public.product_collections pc
                ON pc.shop_id = pcl.shop_id
               AND pc.id = pcl.collection_id
            WHERE p.shop_id = "#,
        );

        builder.push_bind(filters.shop_id);
        builder.push(" AND p.archived_at IS NULL");

        if let Some(query) = &filters.query {
            builder.push(" AND p.search_document @@ websearch_to_tsquery('simple', ");
            builder.push_bind(query);
            builder.push(")");
        }

        if let Some(title) = &filters.title {
            builder.push(" AND p.title ILIKE ");
            builder.push_bind(format!("%{title}%"));
        }

        if let Some(category) = &filters.category {
            builder.push(" AND p.category = ");
            builder.push_bind(category);
        }

        if let Some(collection_id) = filters.collection_id {
            builder.push(" AND pc.id = ");
            builder.push_bind(collection_id);
        }

        if let Some(collection_handle) = &filters.collection_handle {
            builder.push(" AND pc.handle = ");
            builder.push_bind(collection_handle);
        }

        if let Some(min_price) = filters.min_price {
            builder.push(" AND COALESCE(p.price_max_amount, p.price_min_amount) >= ");
            builder.push_bind(min_price);
        }

        if let Some(max_price) = filters.max_price {
            builder.push(" AND COALESCE(p.price_min_amount, p.price_max_amount) <= ");
            builder.push_bind(max_price);
        }

        if let Some(available) = filters.available {
            builder.push(" AND p.available_for_sale = ");
            builder.push_bind(available);
        }

        if let Some(tag) = &filters.tag {
            builder.push(" AND ");
            builder.push_bind(tag);
            builder.push(" = ANY(p.tags)");
        }

        if let Some(sku) = &filters.sku {
            builder.push(
                " AND EXISTS (
                    SELECT 1
                    FROM public.product_variants pv
                    WHERE pv.shop_id = p.shop_id
                      AND pv.product_id = p.id
                      AND pv.archived_at IS NULL
                      AND pv.sku ILIKE ",
            );
            builder.push_bind(format!("%{sku}%"));
            builder.push(")");
        }

        if let Some(metafield_key) = &filters.metafield_key {
            builder.push(" AND (");
            builder.push("p.metafields ? ");
            builder.push_bind(metafield_key);

            if let Some(metafield_value) = &filters.metafield_value {
                builder.push(" AND COALESCE(p.metafields -> ");
                builder.push_bind(metafield_key);
                builder.push(" ->> 'value', p.metafields ->> ");
                builder.push_bind(metafield_key);
                builder.push(") = ");
                builder.push_bind(metafield_value);
            }

            builder.push(
                " OR EXISTS (
                    SELECT 1
                    FROM public.product_variants pv
                    WHERE pv.shop_id = p.shop_id
                      AND pv.product_id = p.id
                      AND pv.archived_at IS NULL
                      AND pv.metafields ? ",
            );
            builder.push_bind(metafield_key);
            if let Some(metafield_value) = &filters.metafield_value {
                builder.push(" AND COALESCE(pv.metafields -> ");
                builder.push_bind(metafield_key);
                builder.push(" ->> 'value', pv.metafields ->> ");
                builder.push_bind(metafield_key);
                builder.push(") = ");
                builder.push_bind(metafield_value);
            }
            builder.push("))");
        }

        if let Some(cursor) = &filters.cursor {
            match filters.sort {
                ProductSort::Newest | ProductSort::Relevance => {
                    if let Some(updated_at) = cursor.updated_at {
                        builder.push(" AND (p.updated_at < ");
                        builder.push_bind(updated_at);
                        builder.push(" OR (p.updated_at = ");
                        builder.push_bind(updated_at);
                        builder.push(" AND p.id < ");
                        builder.push_bind(cursor.product_id);
                        builder.push("))");
                    }
                }
                ProductSort::PriceAsc => {
                    if let Some(price_min_amount) = cursor.price_min_amount {
                        builder.push(
                            " AND (
                                COALESCE(p.price_min_amount, 999999999.0) > ",
                        );
                        builder.push_bind(price_min_amount);
                        builder.push(" OR (COALESCE(p.price_min_amount, 999999999.0) = ");
                        builder.push_bind(price_min_amount);
                        builder.push(" AND p.id > ");
                        builder.push_bind(cursor.product_id);
                        builder.push("))");
                    }
                }
                ProductSort::PriceDesc => {
                    if let Some(price_min_amount) = cursor.price_min_amount {
                        builder.push(
                            " AND (
                                COALESCE(p.price_min_amount, -1.0) < ",
                        );
                        builder.push_bind(price_min_amount);
                        builder.push(" OR (COALESCE(p.price_min_amount, -1.0) = ");
                        builder.push_bind(price_min_amount);
                        builder.push(" AND p.id < ");
                        builder.push_bind(cursor.product_id);
                        builder.push("))");
                    }
                }
            }
        }

        builder.push(" ORDER BY ");
        match filters.sort {
            ProductSort::Relevance if filters.query.is_some() => {
                builder.push("ts_rank(p.search_document, websearch_to_tsquery('simple', ");
                builder.push_bind(filters.query.as_ref().expect("query checked"));
                builder.push(")) DESC, p.updated_at DESC, p.id DESC");
            }
            ProductSort::PriceAsc => {
                builder.push("COALESCE(p.price_min_amount, 999999999.0) ASC, p.id ASC");
            }
            ProductSort::PriceDesc => {
                builder.push("COALESCE(p.price_min_amount, -1.0) DESC, p.id DESC");
            }
            ProductSort::Newest | ProductSort::Relevance => {
                builder.push("p.updated_at DESC, p.id DESC");
            }
        }

        builder.push(" LIMIT ");
        builder.push_bind(filters.limit + 1);

        let rows = builder
            .build_query_as::<ProductRow>()
            .fetch_all(self.database.pool())
            .await?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    pub async fn upsert_product(&self, record: &UpsertProductRecord) -> Result<Product> {
        let row = sqlx::query_as::<_, ProductRow>(
            r#"
            INSERT INTO public.products (
                shop_id,
                shopify_product_id,
                handle,
                title,
                body_html,
                vendor,
                product_type,
                category,
                status,
                available_for_sale,
                price_min_amount,
                price_max_amount,
                currency_code,
                image_url,
                online_store_url,
                tags,
                metafields,
                source_text,
                product_payload,
                shopify_updated_at,
                archived_at
            )
            VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, NULL
            )
            ON CONFLICT (shop_id, shopify_product_id) DO UPDATE
            SET
                handle = EXCLUDED.handle,
                title = EXCLUDED.title,
                body_html = EXCLUDED.body_html,
                vendor = EXCLUDED.vendor,
                product_type = EXCLUDED.product_type,
                category = EXCLUDED.category,
                status = EXCLUDED.status,
                available_for_sale = EXCLUDED.available_for_sale,
                price_min_amount = EXCLUDED.price_min_amount,
                price_max_amount = EXCLUDED.price_max_amount,
                currency_code = EXCLUDED.currency_code,
                image_url = EXCLUDED.image_url,
                online_store_url = EXCLUDED.online_store_url,
                tags = EXCLUDED.tags,
                metafields = EXCLUDED.metafields,
                source_text = EXCLUDED.source_text,
                product_payload = EXCLUDED.product_payload,
                shopify_updated_at = EXCLUDED.shopify_updated_at,
                archived_at = NULL,
                updated_at = now()
            RETURNING
                id,
                shop_id,
                shopify_product_id,
                handle,
                title,
                body_html,
                vendor,
                product_type,
                category,
                status,
                available_for_sale,
                price_min_amount::double precision AS price_min_amount,
                price_max_amount::double precision AS price_max_amount,
                currency_code,
                image_url,
                online_store_url,
                tags,
                metafields,
                source_text,
                product_payload,
                shopify_updated_at,
                archived_at,
                created_at,
                updated_at
            "#,
        )
        .bind(record.shop_id)
        .bind(&record.shopify_product_id)
        .bind(&record.handle)
        .bind(&record.title)
        .bind(&record.body_html)
        .bind(&record.vendor)
        .bind(&record.product_type)
        .bind(&record.category)
        .bind(&record.status)
        .bind(record.available_for_sale)
        .bind(record.price_min_amount)
        .bind(record.price_max_amount)
        .bind(&record.currency_code)
        .bind(&record.image_url)
        .bind(&record.online_store_url)
        .bind(&record.tags)
        .bind(&record.metafields)
        .bind(&record.source_text)
        .bind(&record.product_payload)
        .bind(record.shopify_updated_at)
        .fetch_one(self.database.pool())
        .await?;

        Ok(row.into())
    }

    pub async fn upsert_variant(
        &self,
        record: &UpsertProductVariantRecord,
    ) -> Result<ProductVariant> {
        let row = sqlx::query_as::<_, ProductVariantRow>(
            r#"
            INSERT INTO public.product_variants (
                shop_id,
                product_id,
                shopify_variant_id,
                title,
                sku,
                barcode,
                option_values,
                price_amount,
                compare_at_amount,
                currency_code,
                available_for_sale,
                inventory_quantity,
                image_url,
                metafields,
                archived_at
            )
            VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, NULL
            )
            ON CONFLICT (shop_id, shopify_variant_id) DO UPDATE
            SET
                product_id = EXCLUDED.product_id,
                title = EXCLUDED.title,
                sku = EXCLUDED.sku,
                barcode = EXCLUDED.barcode,
                option_values = EXCLUDED.option_values,
                price_amount = EXCLUDED.price_amount,
                compare_at_amount = EXCLUDED.compare_at_amount,
                currency_code = EXCLUDED.currency_code,
                available_for_sale = EXCLUDED.available_for_sale,
                inventory_quantity = EXCLUDED.inventory_quantity,
                image_url = EXCLUDED.image_url,
                metafields = EXCLUDED.metafields,
                archived_at = NULL,
                updated_at = now()
            RETURNING
                id,
                shop_id,
                product_id,
                shopify_variant_id,
                title,
                sku,
                barcode,
                option_values,
                price_amount::double precision AS price_amount,
                compare_at_amount::double precision AS compare_at_amount,
                currency_code,
                available_for_sale,
                inventory_quantity,
                image_url,
                metafields,
                archived_at,
                created_at,
                updated_at
            "#,
        )
        .bind(record.shop_id)
        .bind(record.product_id)
        .bind(&record.shopify_variant_id)
        .bind(&record.title)
        .bind(&record.sku)
        .bind(&record.barcode)
        .bind(&record.option_values)
        .bind(record.price_amount)
        .bind(record.compare_at_amount)
        .bind(&record.currency_code)
        .bind(record.available_for_sale)
        .bind(record.inventory_quantity)
        .bind(&record.image_url)
        .bind(&record.metafields)
        .fetch_one(self.database.pool())
        .await?;

        Ok(row.into())
    }

    pub async fn archive_missing_variants(
        &self,
        shop_id: Uuid,
        product_id: Uuid,
        keep_shopify_variant_ids: &[String],
    ) -> Result<()> {
        sqlx::query(
            r#"
            UPDATE public.product_variants
            SET
                archived_at = now(),
                updated_at = now()
            WHERE shop_id = $1
              AND product_id = $2
              AND NOT (shopify_variant_id = ANY($3))
            "#,
        )
        .bind(shop_id)
        .bind(product_id)
        .bind(keep_shopify_variant_ids)
        .execute(self.database.pool())
        .await?;

        Ok(())
    }

    pub async fn upsert_collection(
        &self,
        record: &UpsertProductCollectionRecord,
    ) -> Result<ProductCollection> {
        let row = sqlx::query_as::<_, ProductCollectionRow>(
            r#"
            INSERT INTO public.product_collections (
                shop_id,
                shopify_collection_id,
                collection_type,
                handle,
                title,
                description_html,
                image_url,
                rules,
                metafields,
                archived_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NULL)
            ON CONFLICT (shop_id, shopify_collection_id) DO UPDATE
            SET
                collection_type = EXCLUDED.collection_type,
                handle = EXCLUDED.handle,
                title = EXCLUDED.title,
                description_html = EXCLUDED.description_html,
                image_url = EXCLUDED.image_url,
                rules = EXCLUDED.rules,
                metafields = EXCLUDED.metafields,
                archived_at = NULL,
                updated_at = now()
            RETURNING
                id,
                shop_id,
                shopify_collection_id,
                collection_type,
                handle,
                title,
                description_html,
                image_url,
                rules,
                metafields,
                archived_at,
                created_at,
                updated_at
            "#,
        )
        .bind(record.shop_id)
        .bind(&record.shopify_collection_id)
        .bind(&record.collection_type)
        .bind(&record.handle)
        .bind(&record.title)
        .bind(&record.description_html)
        .bind(&record.image_url)
        .bind(&record.rules)
        .bind(&record.metafields)
        .fetch_one(self.database.pool())
        .await?;

        Ok(row.into())
    }

    pub async fn replace_product_collections(
        &self,
        shop_id: Uuid,
        product_id: Uuid,
        collection_ids: &[Uuid],
    ) -> Result<()> {
        sqlx::query(
            r#"
            DELETE FROM public.product_collection_links
            WHERE shop_id = $1
              AND product_id = $2
            "#,
        )
        .bind(shop_id)
        .bind(product_id)
        .execute(self.database.pool())
        .await?;

        for (position, collection_id) in collection_ids.iter().enumerate() {
            sqlx::query(
                r#"
                INSERT INTO public.product_collection_links (
                    shop_id,
                    product_id,
                    collection_id,
                    position
                )
                VALUES ($1, $2, $3, $4)
                ON CONFLICT (shop_id, product_id, collection_id) DO UPDATE
                SET position = EXCLUDED.position
                "#,
            )
            .bind(shop_id)
            .bind(product_id)
            .bind(collection_id)
            .bind(position as i32)
            .execute(self.database.pool())
            .await?;
        }

        Ok(())
    }

    pub async fn archive_missing_products(
        &self,
        shop_id: Uuid,
        keep_shopify_product_ids: &[String],
    ) -> Result<u64> {
        let result = sqlx::query(
            r#"
            UPDATE public.products
            SET
                archived_at = now(),
                updated_at = now()
            WHERE shop_id = $1
              AND NOT (shopify_product_id = ANY($2))
            "#,
        )
        .bind(shop_id)
        .bind(keep_shopify_product_ids)
        .execute(self.database.pool())
        .await?;

        Ok(result.rows_affected())
    }

    pub async fn archive_by_shopify_id(
        &self,
        shop_id: Uuid,
        shopify_product_id: &str,
    ) -> Result<u64> {
        let result = sqlx::query(
            r#"
            UPDATE public.products
            SET
                archived_at = now(),
                updated_at = now()
            WHERE shop_id = $1
              AND shopify_product_id = $2
            "#,
        )
        .bind(shop_id)
        .bind(shopify_product_id)
        .execute(self.database.pool())
        .await?;

        Ok(result.rows_affected())
    }

    pub async fn touch_reindex(&self, shop_id: Uuid, product_id: Uuid) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO public.product_embeddings (
                product_id,
                shop_id,
                source_text,
                embedding,
                model_name,
                content_hash,
                generated_at,
                updated_at
            )
            SELECT
                p.id,
                p.shop_id,
                p.source_text,
                NULL,
                NULL,
                encode(digest(p.source_text, 'sha256'), 'hex'),
                NULL,
                now()
            FROM public.products p
            WHERE p.shop_id = $1
              AND p.id = $2
            ON CONFLICT (product_id) DO UPDATE
            SET
                source_text = EXCLUDED.source_text,
                embedding = NULL,
                model_name = NULL,
                content_hash = EXCLUDED.content_hash,
                generated_at = NULL,
                updated_at = now()
            "#,
        )
        .bind(shop_id)
        .bind(product_id)
        .execute(self.database.pool())
        .await?;

        Ok(())
    }

    pub async fn list_embedding_candidates(
        &self,
        shop_id: Uuid,
        product_reference: Option<&str>,
    ) -> Result<Vec<ProductEmbeddingCandidate>> {
        if let Some(product_reference) = product_reference {
            let trimmed = product_reference.trim();
            if trimmed.is_empty() {
                return Ok(vec![]);
            }

            if let Ok(product_id) = trimmed.parse::<Uuid>() {
                let row = sqlx::query_as::<_, ProductEmbeddingCandidateRow>(
                    r#"
                    SELECT
                        id AS product_id,
                        shopify_product_id,
                        source_text
                    FROM public.products
                    WHERE shop_id = $1
                      AND id = $2
                      AND archived_at IS NULL
                    "#,
                )
                .bind(shop_id)
                .bind(product_id)
                .fetch_optional(self.database.pool())
                .await?;

                return Ok(row
                    .into_iter()
                    .map(Into::into)
                    .collect::<Vec<ProductEmbeddingCandidate>>());
            }

            let row = sqlx::query_as::<_, ProductEmbeddingCandidateRow>(
                r#"
                SELECT
                    id AS product_id,
                    shopify_product_id,
                    source_text
                FROM public.products
                WHERE shop_id = $1
                  AND shopify_product_id = $2
                  AND archived_at IS NULL
                "#,
            )
            .bind(shop_id)
            .bind(trimmed)
            .fetch_optional(self.database.pool())
            .await?;

            return Ok(row
                .into_iter()
                .map(Into::into)
                .collect::<Vec<ProductEmbeddingCandidate>>());
        }

        let rows = sqlx::query_as::<_, ProductEmbeddingCandidateRow>(
            r#"
            SELECT
                id AS product_id,
                shopify_product_id,
                source_text
            FROM public.products
            WHERE shop_id = $1
              AND archived_at IS NULL
            ORDER BY updated_at DESC
            "#,
        )
        .bind(shop_id)
        .fetch_all(self.database.pool())
        .await?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    pub async fn upsert_embedding(
        &self,
        shop_id: Uuid,
        product_id: Uuid,
        source_text: &str,
        model_name: Option<&str>,
        embedding: &[f32],
    ) -> Result<()> {
        let embedding_literal = format!(
            "[{}]",
            embedding
                .iter()
                .map(|value| value.to_string())
                .collect::<Vec<_>>()
                .join(",")
        );

        sqlx::query(
            r#"
            INSERT INTO public.product_embeddings (
                product_id,
                shop_id,
                source_text,
                embedding,
                model_name,
                content_hash,
                generated_at,
                updated_at
            )
            VALUES (
                $1,
                $2,
                $3,
                $4::vector,
                $5,
                encode(digest($3, 'sha256'), 'hex'),
                now(),
                now()
            )
            ON CONFLICT (product_id) DO UPDATE
            SET
                source_text = EXCLUDED.source_text,
                embedding = EXCLUDED.embedding,
                model_name = EXCLUDED.model_name,
                content_hash = EXCLUDED.content_hash,
                generated_at = EXCLUDED.generated_at,
                updated_at = now()
            "#,
        )
        .bind(product_id)
        .bind(shop_id)
        .bind(source_text)
        .bind(embedding_literal)
        .bind(model_name)
        .execute(self.database.pool())
        .await?;

        Ok(())
    }

    pub async fn find_card_sources(
        &self,
        shop_id: Uuid,
        product_ids: &[Uuid],
    ) -> Result<Vec<ProductCardSource>> {
        if product_ids.is_empty() {
            return Ok(vec![]);
        }

        let rows = sqlx::query_as::<_, ProductCardSourceRow>(
            r#"
            SELECT
                p.id AS product_id,
                p.shopify_product_id,
                p.handle,
                p.title,
                p.vendor,
                p.category,
                p.available_for_sale,
                p.price_min_amount::double precision AS price_min_amount,
                p.price_max_amount::double precision AS price_max_amount,
                p.currency_code,
                p.image_url,
                p.online_store_url,
                pv.id AS variant_id,
                pv.shopify_variant_id,
                pv.title AS variant_title,
                pv.price_amount::double precision AS variant_price_amount,
                pv.available_for_sale AS variant_available_for_sale
            FROM public.products p
            LEFT JOIN LATERAL (
                SELECT
                    id,
                    shopify_variant_id,
                    title,
                    price_amount,
                    available_for_sale
                FROM public.product_variants
                WHERE shop_id = p.shop_id
                  AND product_id = p.id
                  AND archived_at IS NULL
                ORDER BY available_for_sale DESC, price_amount ASC NULLS LAST, created_at ASC
                LIMIT 1
            ) pv ON TRUE
            WHERE p.shop_id = $1
              AND p.id = ANY($2)
              AND p.archived_at IS NULL
            "#,
        )
        .bind(shop_id)
        .bind(product_ids)
        .fetch_all(self.database.pool())
        .await?;

        let mut sources = rows
            .into_iter()
            .map(Into::into)
            .collect::<Vec<ProductCardSource>>();

        sources.sort_by_key(|source| {
            product_ids
                .iter()
                .position(|candidate| candidate == &source.product_id)
                .unwrap_or(usize::MAX)
        });

        Ok(sources)
    }
}

#[derive(Debug, FromRow)]
struct ProductRow {
    id: Uuid,
    shop_id: Uuid,
    shopify_product_id: String,
    handle: Option<String>,
    title: String,
    body_html: String,
    vendor: Option<String>,
    product_type: Option<String>,
    category: Option<String>,
    status: String,
    available_for_sale: bool,
    price_min_amount: Option<f64>,
    price_max_amount: Option<f64>,
    currency_code: Option<String>,
    image_url: Option<String>,
    online_store_url: Option<String>,
    tags: Vec<String>,
    metafields: Value,
    source_text: String,
    product_payload: Value,
    shopify_updated_at: Option<DateTime<Utc>>,
    archived_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<ProductRow> for Product {
    fn from(value: ProductRow) -> Self {
        Self {
            id: value.id,
            shop_id: value.shop_id,
            shopify_product_id: value.shopify_product_id,
            handle: value.handle,
            title: value.title,
            body_html: value.body_html,
            vendor: value.vendor,
            product_type: value.product_type,
            category: value.category,
            status: value.status,
            available_for_sale: value.available_for_sale,
            price_min_amount: value.price_min_amount,
            price_max_amount: value.price_max_amount,
            currency_code: value.currency_code,
            image_url: value.image_url,
            online_store_url: value.online_store_url,
            tags: value.tags,
            metafields: value.metafields,
            source_text: value.source_text,
            product_payload: value.product_payload,
            shopify_updated_at: value.shopify_updated_at,
            archived_at: value.archived_at,
            created_at: value.created_at,
            updated_at: value.updated_at,
        }
    }
}

#[derive(Debug, FromRow)]
struct ProductVariantRow {
    id: Uuid,
    shop_id: Uuid,
    product_id: Uuid,
    shopify_variant_id: String,
    title: String,
    sku: Option<String>,
    barcode: Option<String>,
    option_values: Value,
    price_amount: Option<f64>,
    compare_at_amount: Option<f64>,
    currency_code: Option<String>,
    available_for_sale: bool,
    inventory_quantity: Option<i32>,
    image_url: Option<String>,
    metafields: Value,
    archived_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<ProductVariantRow> for ProductVariant {
    fn from(value: ProductVariantRow) -> Self {
        Self {
            id: value.id,
            shop_id: value.shop_id,
            product_id: value.product_id,
            shopify_variant_id: value.shopify_variant_id,
            title: value.title,
            sku: value.sku,
            barcode: value.barcode,
            option_values: value.option_values,
            price_amount: value.price_amount,
            compare_at_amount: value.compare_at_amount,
            currency_code: value.currency_code,
            available_for_sale: value.available_for_sale,
            inventory_quantity: value.inventory_quantity,
            image_url: value.image_url,
            metafields: value.metafields,
            archived_at: value.archived_at,
            created_at: value.created_at,
            updated_at: value.updated_at,
        }
    }
}

#[derive(Debug, FromRow)]
struct ProductCollectionRow {
    id: Uuid,
    shop_id: Uuid,
    shopify_collection_id: String,
    collection_type: String,
    handle: Option<String>,
    title: String,
    description_html: String,
    image_url: Option<String>,
    rules: Value,
    metafields: Value,
    archived_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<ProductCollectionRow> for ProductCollection {
    fn from(value: ProductCollectionRow) -> Self {
        Self {
            id: value.id,
            shop_id: value.shop_id,
            shopify_collection_id: value.shopify_collection_id,
            collection_type: value.collection_type,
            handle: value.handle,
            title: value.title,
            description_html: value.description_html,
            image_url: value.image_url,
            rules: value.rules,
            metafields: value.metafields,
            archived_at: value.archived_at,
            created_at: value.created_at,
            updated_at: value.updated_at,
        }
    }
}

#[derive(Debug, FromRow)]
struct ProductCardSourceRow {
    product_id: Uuid,
    shopify_product_id: String,
    handle: Option<String>,
    title: String,
    vendor: Option<String>,
    category: Option<String>,
    available_for_sale: bool,
    price_min_amount: Option<f64>,
    price_max_amount: Option<f64>,
    currency_code: Option<String>,
    image_url: Option<String>,
    online_store_url: Option<String>,
    variant_id: Option<Uuid>,
    shopify_variant_id: Option<String>,
    variant_title: Option<String>,
    variant_price_amount: Option<f64>,
    variant_available_for_sale: Option<bool>,
}

#[derive(Debug, FromRow)]
struct ProductEmbeddingCandidateRow {
    product_id: Uuid,
    shopify_product_id: String,
    source_text: String,
}

impl From<ProductCardSourceRow> for ProductCardSource {
    fn from(value: ProductCardSourceRow) -> Self {
        Self {
            product_id: value.product_id,
            shopify_product_id: value.shopify_product_id,
            handle: value.handle,
            title: value.title,
            vendor: value.vendor,
            category: value.category,
            available_for_sale: value.available_for_sale,
            price_min_amount: value.price_min_amount,
            price_max_amount: value.price_max_amount,
            currency_code: value.currency_code,
            image_url: value.image_url,
            online_store_url: value.online_store_url,
            variant_id: value.variant_id,
            shopify_variant_id: value.shopify_variant_id,
            variant_title: value.variant_title,
            variant_price_amount: value.variant_price_amount,
            variant_available_for_sale: value.variant_available_for_sale,
        }
    }
}

impl From<ProductEmbeddingCandidateRow> for ProductEmbeddingCandidate {
    fn from(value: ProductEmbeddingCandidateRow) -> Self {
        Self {
            product_id: value.product_id,
            shopify_product_id: value.shopify_product_id,
            source_text: value.source_text,
        }
    }
}
