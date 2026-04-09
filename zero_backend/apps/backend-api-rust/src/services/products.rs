use crate::{
    error::{ApiError, ApiResult},
    guards::AuthenticatedActor,
    repositories::{ProductRepository, ProductSearchCursor, ProductSearchRecord},
    services::{
        access::require_operator,
        cache::AppCache,
        jobs::JobEnqueuer,
        sync_jobs::{BackgroundJob, BackgroundJobEnvelope, EnqueuedJob},
    },
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use shared_domain::Product;
use std::sync::Arc;
use tracing::warn;
use uuid::Uuid;

pub use crate::repositories::ProductSort;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductSearchFilters {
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
    pub cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductSearchPage {
    pub items: Vec<Product>,
    pub next_cursor: Option<String>,
}

#[derive(Clone)]
pub struct ProductService {
    repository: ProductRepository,
    cache: AppCache,
    job_enqueuer: Arc<dyn JobEnqueuer>,
    sync_queue_name: String,
}

impl ProductService {
    pub fn new(
        repository: ProductRepository,
        cache: AppCache,
        job_enqueuer: Arc<dyn JobEnqueuer>,
        sync_queue_name: String,
    ) -> Self {
        Self {
            repository,
            cache,
            job_enqueuer,
            sync_queue_name,
        }
    }

    pub async fn get_by_id(
        &self,
        actor: &AuthenticatedActor,
        product_id: Uuid,
    ) -> ApiResult<Product> {
        require_operator(actor)?;

        match self
            .cache
            .get_product_detail(actor.shop_id, product_id)
            .await
        {
            Ok(Some(product)) => return Ok(product),
            Ok(None) => {}
            Err(error) => {
                warn!(
                    shop_id = %actor.shop_id,
                    product_id = %product_id,
                    error = %error,
                    "product detail cache lookup failed; falling back to database"
                );
            }
        }

        let product = self
            .repository
            .find_by_id(actor.shop_id, product_id)
            .await?
            .ok_or_else(|| ApiError::NotFound(format!("product `{product_id}` not found")))?;

        if let Err(error) = self
            .cache
            .set_product_detail(actor.shop_id, product_id, &product)
            .await
        {
            warn!(
                shop_id = %actor.shop_id,
                product_id = %product_id,
                error = %error,
                "product detail cache write failed; continuing without cache"
            );
        }

        Ok(product)
    }

    pub async fn search(
        &self,
        actor: &AuthenticatedActor,
        filters: ProductSearchFilters,
    ) -> ApiResult<ProductSearchPage> {
        require_operator(actor)?;

        if let (Some(min_price), Some(max_price)) = (filters.min_price, filters.max_price) {
            if min_price > max_price {
                return Err(ApiError::validation(
                    "min_price cannot be greater than max_price",
                ));
            }
        }

        let cache_hash = filters_hash(&filters)?;
        match self
            .cache
            .get_product_search(actor.shop_id, &cache_hash)
            .await
        {
            Ok(Some(page)) => return Ok(page),
            Ok(None) => {}
            Err(error) => {
                warn!(
                    shop_id = %actor.shop_id,
                    cache_hash,
                    error = %error,
                    "product search cache lookup failed; falling back to database"
                );
            }
        }

        let cursor = decode_cursor(filters.cursor.as_deref())?;
        let mut products = self
            .repository
            .search(&ProductSearchRecord {
                shop_id: actor.shop_id,
                query: filters.query.clone(),
                title: filters.title.clone(),
                sku: filters.sku.clone(),
                category: filters.category.clone(),
                collection_id: filters.collection_id,
                collection_handle: filters.collection_handle.clone(),
                min_price: filters.min_price,
                max_price: filters.max_price,
                available: filters.available,
                tag: filters.tag.clone(),
                metafield_key: filters.metafield_key.clone(),
                metafield_value: filters.metafield_value.clone(),
                sort: filters.sort.clone(),
                limit: filters.limit,
                cursor,
            })
            .await?;

        let has_more = products.len() as i64 > filters.limit;
        if has_more {
            products.truncate(filters.limit as usize);
        }

        let next_cursor = if has_more {
            products.last().cloned().map(|product| {
                encode_cursor(ProductSearchCursor {
                    updated_at: Some(product.updated_at),
                    price_min_amount: product.price_min_amount,
                    product_id: product.id,
                })
            })
        } else {
            None
        };

        let page = ProductSearchPage {
            items: products,
            next_cursor,
        };

        if let Err(error) = self
            .cache
            .set_product_search(actor.shop_id, &cache_hash, &page)
            .await
        {
            warn!(
                shop_id = %actor.shop_id,
                cache_hash,
                error = %error,
                "product search cache write failed; continuing without cache"
            );
        }

        Ok(page)
    }

    pub async fn enqueue_full_sync(&self, actor: &AuthenticatedActor) -> ApiResult<EnqueuedJob> {
        require_operator(actor)?;
        self.enqueue_job(BackgroundJob::FullCatalogSync {
            shop_id: actor.shop_id,
        })
        .await
    }

    pub async fn enqueue_single_sync(
        &self,
        actor: &AuthenticatedActor,
        product_reference: String,
    ) -> ApiResult<EnqueuedJob> {
        require_operator(actor)?;

        if product_reference.trim().is_empty() {
            return Err(ApiError::validation("product_reference cannot be empty"));
        }

        self.enqueue_job(BackgroundJob::IncrementalProductSync {
            shop_id: actor.shop_id,
            product_reference,
            reason: Some("manual".to_owned()),
        })
        .await
    }

    pub async fn enqueue_reindex(
        &self,
        actor: &AuthenticatedActor,
        product_id: Uuid,
    ) -> ApiResult<EnqueuedJob> {
        require_operator(actor)?;
        self.enqueue_job(BackgroundJob::VectorReindex {
            shop_id: actor.shop_id,
            product_reference: Some(product_id.to_string()),
        })
        .await
    }

    pub async fn invalidate_cache(&self, shop_id: Uuid, product_id: Option<Uuid>) -> ApiResult<()> {
        self.cache
            .bump_product_catalog_version(shop_id)
            .await
            .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?;

        let _ = product_id;

        Ok(())
    }

    async fn enqueue_job(&self, job: BackgroundJob) -> ApiResult<EnqueuedJob> {
        let envelope = BackgroundJobEnvelope::new(job);
        let job_type = envelope.job_type().to_owned();

        self.job_enqueuer
            .enqueue(
                &self.sync_queue_name,
                serde_json::to_value(&envelope)
                    .map_err(|error| ApiError::Internal(error.into()))?,
            )
            .await
            .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?;

        Ok(EnqueuedJob {
            job_id: envelope.job_id,
            queue_name: self.sync_queue_name.clone(),
            job_type,
            correlation_id: envelope.correlation_id,
            enqueued_at: envelope.enqueued_at,
        })
    }
}

fn filters_hash(filters: &ProductSearchFilters) -> ApiResult<String> {
    let payload = serde_json::to_vec(filters).map_err(|error| ApiError::Internal(error.into()))?;
    let mut hasher = Sha256::new();
    hasher.update(payload);
    Ok(format!("{:x}", hasher.finalize()))
}

fn decode_cursor(cursor: Option<&str>) -> ApiResult<Option<ProductSearchCursor>> {
    let Some(cursor) = cursor else {
        return Ok(None);
    };

    let decoded = URL_SAFE_NO_PAD
        .decode(cursor)
        .map_err(|_| ApiError::validation("invalid product search cursor"))?;
    let cursor = serde_json::from_slice::<ProductSearchCursor>(&decoded)
        .map_err(|_| ApiError::validation("invalid product search cursor"))?;
    Ok(Some(cursor))
}

fn encode_cursor(cursor: ProductSearchCursor) -> String {
    URL_SAFE_NO_PAD
        .encode(serde_json::to_vec(&cursor).expect("product search cursor serialization"))
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use uuid::Uuid;

    use super::{decode_cursor, encode_cursor, filters_hash, ProductSearchFilters, ProductSort};

    #[test]
    fn cache_hash_changes_with_filters() {
        let base = ProductSearchFilters {
            shop_id: Uuid::parse_str("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa").expect("shop"),
            query: Some("runner".to_owned()),
            title: None,
            sku: None,
            category: Some("Shoes".to_owned()),
            collection_id: None,
            collection_handle: None,
            min_price: Some(10.0),
            max_price: Some(50.0),
            available: Some(true),
            tag: Some("sport".to_owned()),
            metafield_key: None,
            metafield_value: None,
            sort: ProductSort::Relevance,
            limit: 20,
            cursor: None,
        };
        let mut changed = base.clone();
        changed.sort = ProductSort::PriceAsc;

        let first = filters_hash(&base).expect("first hash");
        let second = filters_hash(&changed).expect("second hash");

        assert_ne!(first, second);
    }

    #[test]
    fn product_search_cursor_round_trips() {
        let cursor = super::ProductSearchCursor {
            updated_at: Some(Utc::now()),
            price_min_amount: Some(19.5),
            product_id: Uuid::parse_str("bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb").expect("id"),
        };

        let encoded = encode_cursor(cursor.clone());
        let decoded = decode_cursor(Some(&encoded))
            .expect("decoded")
            .expect("cursor");

        assert_eq!(decoded.product_id, cursor.product_id);
        assert_eq!(decoded.price_min_amount, cursor.price_min_amount);
    }
}
