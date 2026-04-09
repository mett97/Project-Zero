use anyhow::Result;
use serde::{de::DeserializeOwned, Serialize};
use shared_domain::Shop;
use shared_redis::RedisStore;
use uuid::Uuid;

const SHOP_CACHE_TTL_SECONDS: u64 = 300;
const PRODUCT_DETAIL_CACHE_TTL_SECONDS: u64 = 300;
const PRODUCT_SEARCH_CACHE_TTL_SECONDS: u64 = 60;

#[derive(Clone)]
pub struct AppCache {
    redis: RedisStore,
}

impl AppCache {
    pub fn new(redis: RedisStore) -> Self {
        Self { redis }
    }

    pub async fn get_shop_by_id(&self, shop_id: Uuid) -> Result<Option<Shop>> {
        self.redis.get_json(&shop_id_key(shop_id)).await
    }

    pub async fn get_shop_by_domain(&self, shop_domain: &str) -> Result<Option<Shop>> {
        self.redis.get_json(&shop_domain_key(shop_domain)).await
    }

    pub async fn set_shop(&self, shop: &Shop) -> Result<()> {
        self.redis
            .set_json_with_ttl(&shop_id_key(shop.id), shop, SHOP_CACHE_TTL_SECONDS)
            .await?;
        self.redis
            .set_json_with_ttl(
                &shop_domain_key(&shop.shop_domain),
                shop,
                SHOP_CACHE_TTL_SECONDS,
            )
            .await
    }

    pub async fn invalidate_shop(&self, shop_id: Uuid, shop_domain: &str) -> Result<()> {
        self.redis
            .delete_many(&vec![shop_id_key(shop_id), shop_domain_key(shop_domain)])
            .await
    }

    pub async fn product_catalog_version(&self, shop_id: Uuid) -> Result<i64> {
        Ok(self
            .redis
            .get_i64(&product_catalog_version_key(shop_id))
            .await?
            .unwrap_or(0))
    }

    pub async fn bump_product_catalog_version(&self, shop_id: Uuid) -> Result<i64> {
        self.redis
            .increment(&product_catalog_version_key(shop_id))
            .await
    }

    pub async fn get_product_detail<T>(&self, shop_id: Uuid, product_id: Uuid) -> Result<Option<T>>
    where
        T: DeserializeOwned,
    {
        let version = self.product_catalog_version(shop_id).await?;
        self.redis
            .get_json(&product_detail_key(shop_id, version, product_id))
            .await
    }

    pub async fn set_product_detail<T>(
        &self,
        shop_id: Uuid,
        product_id: Uuid,
        value: &T,
    ) -> Result<()>
    where
        T: Serialize,
    {
        let version = self.product_catalog_version(shop_id).await?;
        self.redis
            .set_json_with_ttl(
                &product_detail_key(shop_id, version, product_id),
                value,
                PRODUCT_DETAIL_CACHE_TTL_SECONDS,
            )
            .await
    }

    pub async fn get_product_search<T>(&self, shop_id: Uuid, hash: &str) -> Result<Option<T>>
    where
        T: DeserializeOwned,
    {
        let version = self.product_catalog_version(shop_id).await?;
        self.redis
            .get_json(&product_search_key(shop_id, version, hash))
            .await
    }

    pub async fn set_product_search<T>(&self, shop_id: Uuid, hash: &str, value: &T) -> Result<()>
    where
        T: Serialize,
    {
        let version = self.product_catalog_version(shop_id).await?;
        self.redis
            .set_json_with_ttl(
                &product_search_key(shop_id, version, hash),
                value,
                PRODUCT_SEARCH_CACHE_TTL_SECONDS,
            )
            .await
    }
}

fn shop_id_key(shop_id: Uuid) -> String {
    format!("cache:shop:id:{shop_id}")
}

fn shop_domain_key(shop_domain: &str) -> String {
    format!(
        "cache:shop:domain:{}",
        shop_domain.trim().to_ascii_lowercase()
    )
}

fn product_catalog_version_key(shop_id: Uuid) -> String {
    format!("cache:catalog:version:{shop_id}")
}

fn product_detail_key(shop_id: Uuid, version: i64, product_id: Uuid) -> String {
    format!("cache:product:detail:{shop_id}:{version}:{product_id}")
}

fn product_search_key(shop_id: Uuid, version: i64, hash: &str) -> String {
    format!("cache:product:search:{shop_id}:{version}:{hash}")
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::{
        product_catalog_version_key, product_detail_key, product_search_key, shop_domain_key,
        shop_id_key,
    };

    #[test]
    fn cache_key_naming_is_stable() {
        let shop_id = Uuid::parse_str("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa").expect("shop");
        let product_id = Uuid::parse_str("bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb").expect("product");

        assert_eq!(
            shop_id_key(shop_id),
            "cache:shop:id:aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa"
        );
        assert_eq!(
            shop_domain_key("Demo-Shop.MyShopify.com"),
            "cache:shop:domain:demo-shop.myshopify.com"
        );
        assert_eq!(
            product_catalog_version_key(shop_id),
            "cache:catalog:version:aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa"
        );
        assert_eq!(
            product_detail_key(shop_id, 3, product_id),
            "cache:product:detail:aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa:3:bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb"
        );
        assert_eq!(
            product_search_key(shop_id, 3, "abc"),
            "cache:product:search:aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa:3:abc"
        );
    }
}
