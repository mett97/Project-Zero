use chrono::{DateTime, Utc};
use rocket::form::FromForm;
use serde::{Deserialize, Serialize};
use shared_domain::Product;
use uuid::Uuid;

use crate::{
    error::{ApiError, ApiResult},
    models::common::{normalize_limit, trim_to_option},
    services::{EnqueuedJob, ProductSearchFilters, ProductSearchPage, ProductSort},
};

#[derive(Debug, Clone, Deserialize, FromForm)]
pub struct ProductSearchRequest {
    pub query: Option<String>,
    pub title: Option<String>,
    pub sku: Option<String>,
    pub category: Option<String>,
    pub collection_id: Option<String>,
    pub collection_handle: Option<String>,
    pub min_price: Option<f64>,
    pub max_price: Option<f64>,
    pub available: Option<bool>,
    pub tag: Option<String>,
    pub metafield_key: Option<String>,
    pub metafield_value: Option<String>,
    pub sort: Option<String>,
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

impl ProductSearchRequest {
    pub fn into_filters(self, shop_id: Uuid) -> ApiResult<ProductSearchFilters> {
        if let (Some(min_price), Some(max_price)) = (self.min_price, self.max_price) {
            if min_price > max_price {
                return Err(ApiError::validation(
                    "min_price cannot be greater than max_price",
                ));
            }
        }

        Ok(ProductSearchFilters {
            shop_id,
            query: trim_to_option(self.query),
            title: trim_to_option(self.title),
            sku: trim_to_option(self.sku),
            category: trim_to_option(self.category),
            collection_id: self
                .collection_id
                .map(|value| value.parse::<Uuid>())
                .transpose()
                .map_err(|_| ApiError::validation("invalid collection_id"))?,
            collection_handle: trim_to_option(self.collection_handle),
            min_price: self.min_price,
            max_price: self.max_price,
            available: self.available,
            tag: trim_to_option(self.tag),
            metafield_key: trim_to_option(self.metafield_key),
            metafield_value: trim_to_option(self.metafield_value),
            sort: parse_sort(self.sort.as_deref())?,
            limit: normalize_limit(self.limit)?,
            cursor: trim_to_option(self.cursor),
        })
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ProductResponse {
    pub id: Uuid,
    pub shop_id: Uuid,
    pub shopify_product_id: String,
    pub handle: Option<String>,
    pub title: String,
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
    pub metafields: serde_json::Value,
    pub archived_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<Product> for ProductResponse {
    fn from(value: Product) -> Self {
        Self {
            id: value.id,
            shop_id: value.shop_id,
            shopify_product_id: value.shopify_product_id,
            handle: value.handle,
            title: value.title,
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
            archived_at: value.archived_at,
            created_at: value.created_at,
            updated_at: value.updated_at,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ProductSearchResponse {
    pub items: Vec<ProductResponse>,
    pub next_cursor: Option<String>,
}

impl From<ProductSearchPage> for ProductSearchResponse {
    fn from(value: ProductSearchPage) -> Self {
        Self {
            items: value.items.into_iter().map(Into::into).collect(),
            next_cursor: value.next_cursor,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ProductSyncEnqueuedResponse {
    pub job_id: Uuid,
    pub queue_name: String,
    pub job_type: String,
    pub correlation_id: String,
    pub enqueued_at: DateTime<Utc>,
}

impl From<EnqueuedJob> for ProductSyncEnqueuedResponse {
    fn from(value: EnqueuedJob) -> Self {
        Self {
            job_id: value.job_id,
            queue_name: value.queue_name,
            job_type: value.job_type,
            correlation_id: value.correlation_id,
            enqueued_at: value.enqueued_at,
        }
    }
}

fn parse_sort(value: Option<&str>) -> ApiResult<ProductSort> {
    match value.unwrap_or("relevance") {
        "relevance" => Ok(ProductSort::Relevance),
        "newest" => Ok(ProductSort::Newest),
        "price_asc" => Ok(ProductSort::PriceAsc),
        "price_desc" => Ok(ProductSort::PriceDesc),
        _ => Err(ApiError::validation("invalid sort")),
    }
}

#[cfg(test)]
mod tests {
    use super::ProductSearchRequest;

    #[test]
    fn product_search_filters_parse_advanced_options() {
        let filters = ProductSearchRequest {
            query: Some("runner".to_owned()),
            title: Some("Air".to_owned()),
            sku: Some("SKU-42".to_owned()),
            category: Some("Shoes".to_owned()),
            collection_id: None,
            collection_handle: Some("summer".to_owned()),
            min_price: Some(10.0),
            max_price: Some(50.0),
            available: Some(true),
            tag: Some("sport".to_owned()),
            metafield_key: Some("custom.material".to_owned()),
            metafield_value: Some("leather".to_owned()),
            sort: Some("price_desc".to_owned()),
            cursor: Some("cursor-1".to_owned()),
            limit: Some(20),
        }
        .into_filters(
            uuid::Uuid::parse_str("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa").expect("shop id"),
        )
        .expect("filters");

        assert_eq!(filters.collection_handle.as_deref(), Some("summer"));
        assert_eq!(filters.sort, crate::services::ProductSort::PriceDesc);
        assert_eq!(filters.limit, 20);
    }
}
