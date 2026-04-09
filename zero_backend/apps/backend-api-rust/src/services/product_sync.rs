use std::sync::Arc;

use chrono::{DateTime, Utc};
use serde_json::{json, Map, Value};
use shared_shopify::{
    AccessTokenCipher, ShopifyClient, ShopifyCollectionNode, ShopifyMetafieldNode,
    ShopifyProductNode, ShopifyProductVariantNode, ShopifySelectedOptionNode,
};
use uuid::Uuid;

use crate::{
    error::{ApiError, ApiResult},
    repositories::{
        ProductRepository, UpsertProductCollectionRecord, UpsertProductRecord,
        UpsertProductVariantRecord,
    },
    services::{cache::AppCache, shops::ShopService},
};

// Keep the full-catalog page small enough to stay within Shopify's
// single-query cost ceiling even with deeply nested variants/collections.
const FULL_SYNC_PRODUCTS_PAGE_SIZE: usize = 10;

#[derive(Debug, Clone)]
pub struct ProductSyncResult {
    pub synced_products: usize,
    pub synced_variants: usize,
    pub synced_collections: usize,
    pub archived_products: usize,
    pub completed_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct ProductReindexResult {
    pub product_id: Uuid,
    pub completed_at: DateTime<Utc>,
}

#[derive(Clone)]
pub struct ProductSyncService {
    shops: ShopService,
    products: ProductRepository,
    cache: AppCache,
    shopify_client: ShopifyClient,
    token_cipher: Arc<dyn AccessTokenCipher>,
}

impl ProductSyncService {
    pub fn new(
        shops: ShopService,
        products: ProductRepository,
        cache: AppCache,
        shopify_client: ShopifyClient,
        token_cipher: Arc<dyn AccessTokenCipher>,
    ) -> Self {
        Self {
            shops,
            products,
            cache,
            shopify_client,
            token_cipher,
        }
    }

    pub async fn sync_full(&self, shop_id: Uuid) -> ApiResult<ProductSyncResult> {
        let (shop, access_token) = self.load_shop_credentials(shop_id).await?;
        let mut after_cursor = None;
        let mut keep_shopify_product_ids = Vec::new();
        let mut result = ProductSyncResult {
            synced_products: 0,
            synced_variants: 0,
            synced_collections: 0,
            archived_products: 0,
            completed_at: Utc::now(),
        };

        loop {
            let page = self
                .shopify_client
                .fetch_products_page(
                    &shop.shop_domain,
                    &access_token,
                    after_cursor.as_deref(),
                    FULL_SYNC_PRODUCTS_PAGE_SIZE,
                )
                .await
                .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?;

            if page.items.is_empty() {
                break;
            }

            for node in page.items {
                keep_shopify_product_ids.push(node.id.clone());
                let delta = self.sync_product_node(&shop, &node).await?;
                result.synced_products += 1;
                result.synced_variants += delta.synced_variants;
                result.synced_collections += delta.synced_collections;
            }

            if page.next_cursor.is_none() {
                break;
            }

            after_cursor = page.next_cursor;
        }

        result.archived_products = self
            .products
            .archive_missing_products(shop.id, &keep_shopify_product_ids)
            .await? as usize;
        result.completed_at = Utc::now();

        self.shops
            .mark_catalog_synced(shop.id, result.completed_at)
            .await?;
        self.cache
            .bump_product_catalog_version(shop.id)
            .await
            .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?;

        Ok(result)
    }

    pub async fn sync_single_reference(
        &self,
        shop_id: Uuid,
        product_reference: &str,
    ) -> ApiResult<ProductSyncResult> {
        let (shop, access_token) = self.load_shop_credentials(shop_id).await?;
        let product_gid = self.resolve_product_gid(shop.id, product_reference).await?;
        let completed_at = Utc::now();

        let Some(product_gid) = product_gid else {
            return Ok(ProductSyncResult {
                synced_products: 0,
                synced_variants: 0,
                synced_collections: 0,
                archived_products: 0,
                completed_at,
            });
        };

        let product = self
            .shopify_client
            .fetch_product(&shop.shop_domain, &access_token, &product_gid)
            .await
            .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?;

        let mut result = ProductSyncResult {
            synced_products: 0,
            synced_variants: 0,
            synced_collections: 0,
            archived_products: 0,
            completed_at,
        };

        match product {
            Some(node) => {
                let delta = self.sync_product_node(&shop, &node).await?;
                result.synced_products = 1;
                result.synced_variants = delta.synced_variants;
                result.synced_collections = delta.synced_collections;
            }
            None => {
                result.archived_products = self
                    .products
                    .archive_by_shopify_id(shop.id, &product_gid)
                    .await? as usize;
            }
        }

        self.shops
            .mark_catalog_synced(shop.id, completed_at)
            .await?;
        self.cache
            .bump_product_catalog_version(shop.id)
            .await
            .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?;

        Ok(result)
    }

    pub async fn archive_from_webhook_payload(
        &self,
        shop_id: Uuid,
        payload: &Value,
    ) -> ApiResult<ProductSyncResult> {
        let shopify_product_id = extract_shopify_gid(payload, "Product")
            .ok_or_else(|| ApiError::validation("webhook payload missing product id"))?;
        let archived_products = self
            .products
            .archive_by_shopify_id(shop_id, &shopify_product_id)
            .await? as usize;
        let completed_at = Utc::now();

        self.shops
            .mark_catalog_synced(shop_id, completed_at)
            .await?;
        self.cache
            .bump_product_catalog_version(shop_id)
            .await
            .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?;

        Ok(ProductSyncResult {
            synced_products: 0,
            synced_variants: 0,
            synced_collections: 0,
            archived_products,
            completed_at,
        })
    }

    pub async fn reindex(
        &self,
        shop_id: Uuid,
        product_id: Uuid,
    ) -> ApiResult<ProductReindexResult> {
        let Some(product) = self.products.find_by_id(shop_id, product_id).await? else {
            return Err(ApiError::NotFound(format!(
                "product `{product_id}` not found"
            )));
        };

        self.products.touch_reindex(shop_id, product.id).await?;

        Ok(ProductReindexResult {
            product_id: product.id,
            completed_at: Utc::now(),
        })
    }

    async fn sync_product_node(
        &self,
        shop: &shared_domain::Shop,
        node: &ShopifyProductNode,
    ) -> ApiResult<ProductNodeDelta> {
        let variant_nodes = node
            .variants
            .edges
            .iter()
            .map(|edge| edge.node.clone())
            .collect::<Vec<_>>();
        let price_min_amount = variant_nodes
            .iter()
            .filter_map(|variant| parse_money_amount(variant.price.as_deref()))
            .min_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
        let price_max_amount = variant_nodes
            .iter()
            .filter_map(|variant| parse_money_amount(variant.price.as_deref()))
            .max_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
        let available_for_sale = variant_nodes
            .iter()
            .any(|variant| variant.available_for_sale);
        let image_url = node
            .featured_image
            .as_ref()
            .map(|image| image.url.clone())
            .or_else(|| {
                variant_nodes
                    .iter()
                    .find_map(|variant| variant.image.as_ref().map(|image| image.url.clone()))
            });
        let product = self
            .products
            .upsert_product(&UpsertProductRecord {
                shop_id: shop.id,
                shopify_product_id: node.id.clone(),
                handle: Some(node.handle.clone()),
                title: node.title.clone(),
                body_html: node.description_html.clone(),
                vendor: node.vendor.clone(),
                product_type: node.product_type.clone(),
                category: node.category.as_ref().map(|value| value.name.clone()),
                status: node.status.to_ascii_lowercase(),
                available_for_sale,
                price_min_amount,
                price_max_amount,
                currency_code: shop.currency_code.clone(),
                image_url,
                online_store_url: node.online_store_url.clone(),
                tags: node.tags.clone(),
                metafields: metafields_to_json(&node.metafields.edges),
                source_text: build_source_text(node, &variant_nodes),
                product_payload: serde_json::to_value(node)
                    .map_err(|error| ApiError::Internal(error.into()))?,
                shopify_updated_at: parse_datetime(node.updated_at.as_deref()),
            })
            .await?;

        let mut synced_variants = 0usize;
        let mut keep_variant_ids = Vec::with_capacity(variant_nodes.len());
        for variant in &variant_nodes {
            keep_variant_ids.push(variant.id.clone());
            self.products
                .upsert_variant(&UpsertProductVariantRecord {
                    shop_id: shop.id,
                    product_id: product.id,
                    shopify_variant_id: variant.id.clone(),
                    title: variant.title.clone(),
                    sku: variant.sku.clone(),
                    barcode: variant.barcode.clone(),
                    option_values: selected_options_to_json(&variant.selected_options),
                    price_amount: parse_money_amount(variant.price.as_deref()),
                    compare_at_amount: parse_money_amount(variant.compare_at_price.as_deref()),
                    currency_code: shop.currency_code.clone(),
                    available_for_sale: variant.available_for_sale,
                    inventory_quantity: variant.inventory_quantity,
                    image_url: variant.image.as_ref().map(|image| image.url.clone()),
                    metafields: metafields_to_json(&variant.metafields.edges),
                })
                .await?;
            synced_variants += 1;
        }

        self.products
            .archive_missing_variants(shop.id, product.id, &keep_variant_ids)
            .await?;

        let mut collection_ids = Vec::new();
        for collection in node.collections.edges.iter().map(|edge| &edge.node) {
            let upserted = self
                .products
                .upsert_collection(&UpsertProductCollectionRecord {
                    shop_id: shop.id,
                    shopify_collection_id: collection.id.clone(),
                    collection_type: infer_collection_type(collection).to_owned(),
                    handle: collection.handle.clone(),
                    title: collection.title.clone(),
                    description_html: collection.description_html.clone().unwrap_or_default(),
                    image_url: collection.image.as_ref().map(|image| image.url.clone()),
                    rules: collection.rule_set.clone().unwrap_or_else(|| json!({})),
                    metafields: metafields_to_json(&collection.metafields.edges),
                })
                .await?;
            collection_ids.push(upserted.id);
        }

        self.products
            .replace_product_collections(shop.id, product.id, &collection_ids)
            .await?;

        Ok(ProductNodeDelta {
            synced_variants,
            synced_collections: collection_ids.len(),
        })
    }

    async fn load_shop_credentials(
        &self,
        shop_id: Uuid,
    ) -> ApiResult<(shared_domain::Shop, String)> {
        let shop = self.shops.get_by_id(shop_id).await?;
        let encrypted_token = shop.access_token_encrypted.as_deref().ok_or_else(|| {
            ApiError::Conflict("shop does not have an installed access token".to_owned())
        })?;
        let access_token = self
            .token_cipher
            .decrypt(encrypted_token)
            .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?;

        Ok((shop, access_token))
    }

    async fn resolve_product_gid(
        &self,
        shop_id: Uuid,
        product_reference: &str,
    ) -> ApiResult<Option<String>> {
        let trimmed = product_reference.trim();
        if trimmed.is_empty() {
            return Err(ApiError::validation("product_reference cannot be empty"));
        }

        if trimmed.starts_with("gid://shopify/Product/") {
            return Ok(Some(trimmed.to_owned()));
        }

        if let Ok(product_id) = trimmed.parse::<Uuid>() {
            return Ok(self
                .products
                .find_by_id(shop_id, product_id)
                .await?
                .map(|product| product.shopify_product_id));
        }

        if trimmed.chars().all(|character| character.is_ascii_digit()) {
            return Ok(Some(format!("gid://shopify/Product/{trimmed}")));
        }

        Ok(Some(trimmed.to_owned()))
    }
}

#[derive(Debug, Clone)]
struct ProductNodeDelta {
    synced_variants: usize,
    synced_collections: usize,
}

fn parse_datetime(value: Option<&str>) -> Option<DateTime<Utc>> {
    value.and_then(|value| {
        DateTime::parse_from_rfc3339(value)
            .map(|parsed| parsed.with_timezone(&Utc))
            .ok()
    })
}

fn parse_money_amount(value: Option<&str>) -> Option<f64> {
    value.and_then(|value| value.parse::<f64>().ok())
}

fn build_source_text(
    product: &ShopifyProductNode,
    variants: &[ShopifyProductVariantNode],
) -> String {
    let mut fragments = vec![
        product.title.clone(),
        product.vendor.clone().unwrap_or_default(),
        product
            .category
            .as_ref()
            .map(|category| category.name.clone())
            .unwrap_or_default(),
        product.product_type.clone().unwrap_or_default(),
        product.tags.join(" "),
        product.description_html.clone(),
    ];

    for variant in variants {
        fragments.push(variant.title.clone());
        if let Some(sku) = &variant.sku {
            fragments.push(sku.clone());
        }
        for option in &variant.selected_options {
            fragments.push(option.value.clone());
        }
    }

    fragments
        .into_iter()
        .filter(|fragment| !fragment.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn infer_collection_type(collection: &ShopifyCollectionNode) -> &'static str {
    if collection.rule_set.is_some() {
        "smart"
    } else {
        "custom"
    }
}

fn metafields_to_json(edges: &[shared_shopify::Edge<ShopifyMetafieldNode>]) -> Value {
    let mut object = Map::new();

    for edge in edges {
        let node = &edge.node;
        object.insert(
            format!("{}.{}", node.namespace, node.key),
            json!({
                "namespace": node.namespace,
                "key": node.key,
                "value": node.value,
                "type": node.value_type,
            }),
        );
    }

    Value::Object(object)
}

fn selected_options_to_json(options: &[ShopifySelectedOptionNode]) -> Value {
    let mut object = Map::new();

    for option in options {
        object.insert(option.name.clone(), Value::String(option.value.clone()));
    }

    Value::Object(object)
}

fn extract_shopify_gid(payload: &Value, resource: &str) -> Option<String> {
    if let Some(gid) = payload.get("admin_graphql_api_id").and_then(Value::as_str) {
        return Some(gid.to_owned());
    }

    payload.get("id").and_then(|value| match value {
        Value::Number(number) => number
            .as_i64()
            .map(|id| format!("gid://shopify/{resource}/{id}")),
        Value::String(raw) if raw.starts_with("gid://shopify/") => Some(raw.clone()),
        Value::String(raw) if raw.chars().all(|character| character.is_ascii_digit()) => {
            Some(format!("gid://shopify/{resource}/{raw}"))
        }
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use shared_shopify::{
        Connection, Edge, PageInfo, ShopifyCollectionNode, ShopifyImageNode, ShopifyMetafieldNode,
        ShopifyProductNode, ShopifyProductVariantNode, ShopifySelectedOptionNode,
        ShopifyTaxonomyCategoryNode,
    };

    use super::{
        build_source_text, extract_shopify_gid, infer_collection_type, metafields_to_json,
        selected_options_to_json,
    };

    #[test]
    fn maps_shopify_product_to_source_text() {
        let product = ShopifyProductNode {
            id: "gid://shopify/Product/1".to_owned(),
            title: "Runner".to_owned(),
            handle: "runner".to_owned(),
            description_html: "Fast shoe".to_owned(),
            vendor: Some("Acme".to_owned()),
            product_type: Some("Shoes".to_owned()),
            tags: vec!["sport".to_owned(), "new".to_owned()],
            status: "ACTIVE".to_owned(),
            updated_at: None,
            online_store_url: None,
            featured_image: Some(ShopifyImageNode {
                url: "https://example.com/image.png".to_owned(),
            }),
            category: Some(ShopifyTaxonomyCategoryNode {
                name: "Running".to_owned(),
            }),
            metafields: empty_connection(),
            collections: empty_connection(),
            variants: empty_connection(),
        };
        let variants = vec![ShopifyProductVariantNode {
            id: "gid://shopify/ProductVariant/1".to_owned(),
            title: "42".to_owned(),
            sku: Some("SKU-42".to_owned()),
            barcode: None,
            price: Some("10.00".to_owned()),
            compare_at_price: None,
            available_for_sale: true,
            inventory_quantity: Some(4),
            image: None,
            updated_at: None,
            selected_options: vec![ShopifySelectedOptionNode {
                name: "Size".to_owned(),
                value: "42".to_owned(),
            }],
            metafields: empty_connection(),
        }];

        let source_text = build_source_text(&product, &variants);

        assert!(source_text.contains("Runner"));
        assert!(source_text.contains("Acme"));
        assert!(source_text.contains("SKU-42"));
        assert!(source_text.contains("42"));
    }

    #[test]
    fn metafields_and_selected_options_are_normalized() {
        let metafields = metafields_to_json(&[Edge {
            cursor: "c1".to_owned(),
            node: ShopifyMetafieldNode {
                namespace: "custom".to_owned(),
                key: "material".to_owned(),
                value: "leather".to_owned(),
                value_type: "single_line_text_field".to_owned(),
            },
        }]);
        let options = selected_options_to_json(&[ShopifySelectedOptionNode {
            name: "Size".to_owned(),
            value: "42".to_owned(),
        }]);

        assert_eq!(
            metafields["custom.material"]["value"].as_str(),
            Some("leather")
        );
        assert_eq!(options["Size"].as_str(), Some("42"));
    }

    #[test]
    fn extracts_gid_from_delete_payload() {
        let payload = json!({ "id": 1234 });
        assert_eq!(
            extract_shopify_gid(&payload, "Product").as_deref(),
            Some("gid://shopify/Product/1234")
        );
    }

    #[test]
    fn infers_collection_type_from_rule_set() {
        let smart = ShopifyCollectionNode {
            id: "gid://shopify/Collection/1".to_owned(),
            title: "Smart".to_owned(),
            handle: Some("smart".to_owned()),
            description_html: None,
            updated_at: None,
            image: None,
            rule_set: Some(json!({ "appliedDisjunctively": false })),
            metafields: empty_connection(),
        };

        assert_eq!(infer_collection_type(&smart), "smart");
    }

    fn empty_connection<T>() -> Connection<T> {
        Connection {
            edges: vec![],
            page_info: PageInfo {
                has_next_page: false,
                end_cursor: None,
            },
        }
    }
}
