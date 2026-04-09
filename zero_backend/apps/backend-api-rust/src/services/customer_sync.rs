use std::sync::Arc;

use chrono::{DateTime, Utc};
use shared_shopify::{AccessTokenCipher, ShopifyClient, ShopifyCustomerNode};
use uuid::Uuid;

use crate::{
    error::{ApiError, ApiResult},
    repositories::{ConversationRepository, CustomerRepository, UpsertCustomerRecord},
    services::shops::ShopService,
};

#[derive(Debug, Clone)]
pub struct CustomerSyncResult {
    pub synced_customers: usize,
    pub linked_conversations: usize,
    pub completed_at: DateTime<Utc>,
}

#[derive(Clone)]
pub struct CustomerSyncService {
    shops: ShopService,
    customers: CustomerRepository,
    conversations: ConversationRepository,
    shopify_client: ShopifyClient,
    token_cipher: Arc<dyn AccessTokenCipher>,
}

impl CustomerSyncService {
    pub fn new(
        shops: ShopService,
        customers: CustomerRepository,
        conversations: ConversationRepository,
        shopify_client: ShopifyClient,
        token_cipher: Arc<dyn AccessTokenCipher>,
    ) -> Self {
        Self {
            shops,
            customers,
            conversations,
            shopify_client,
            token_cipher,
        }
    }

    pub async fn sync_full(&self, shop_id: Uuid) -> ApiResult<CustomerSyncResult> {
        let (shop, access_token) = self.load_shop_credentials(shop_id).await?;
        let mut after_cursor = None;
        let mut synced_customers = 0usize;
        let mut linked_conversations = 0usize;

        loop {
            let page = self
                .shopify_client
                .fetch_customers_page(
                    &shop.shop_domain,
                    &access_token,
                    after_cursor.as_deref(),
                    100,
                )
                .await
                .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?;

            if page.items.is_empty() {
                break;
            }

            for node in page.items {
                let linked = self.sync_customer_node(shop.id, &node).await?;
                synced_customers += 1;
                linked_conversations += linked;
            }

            if page.next_cursor.is_none() {
                break;
            }

            after_cursor = page.next_cursor;
        }

        let completed_at = Utc::now();
        self.shops
            .mark_customer_synced(shop.id, completed_at)
            .await?;

        Ok(CustomerSyncResult {
            synced_customers,
            linked_conversations,
            completed_at,
        })
    }

    pub async fn sync_single_reference(
        &self,
        shop_id: Uuid,
        customer_reference: &str,
    ) -> ApiResult<CustomerSyncResult> {
        let (shop, access_token) = self.load_shop_credentials(shop_id).await?;
        let customer_gid = self
            .resolve_customer_gid(shop.id, customer_reference)
            .await?;
        let completed_at = Utc::now();

        let Some(customer_gid) = customer_gid else {
            return Ok(CustomerSyncResult {
                synced_customers: 0,
                linked_conversations: 0,
                completed_at,
            });
        };

        let customer = self
            .shopify_client
            .fetch_customer(&shop.shop_domain, &access_token, &customer_gid)
            .await
            .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?;

        let linked_conversations = match customer.as_ref() {
            Some(node) => self.sync_customer_node(shop.id, node).await?,
            None => 0,
        };

        self.shops
            .mark_customer_synced(shop.id, completed_at)
            .await?;

        Ok(CustomerSyncResult {
            synced_customers: if customer.is_some() { 1 } else { 0 },
            linked_conversations,
            completed_at,
        })
    }

    async fn sync_customer_node(
        &self,
        shop_id: Uuid,
        node: &ShopifyCustomerNode,
    ) -> ApiResult<usize> {
        let customer = self
            .customers
            .upsert(&customer_upsert_record(shop_id, node)?)
            .await?;

        let linked_conversations = self
            .conversations
            .attach_customer_matches(
                shop_id,
                customer.id,
                customer.email.as_deref(),
                customer.phone.as_deref(),
            )
            .await? as usize;

        Ok(linked_conversations)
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

    async fn resolve_customer_gid(
        &self,
        shop_id: Uuid,
        customer_reference: &str,
    ) -> ApiResult<Option<String>> {
        let trimmed = customer_reference.trim();
        if trimmed.is_empty() {
            return Err(ApiError::validation("customer_reference cannot be empty"));
        }

        if trimmed.starts_with("gid://shopify/Customer/") {
            return Ok(Some(trimmed.to_owned()));
        }

        if let Ok(customer_id) = trimmed.parse::<Uuid>() {
            return Ok(self
                .customers
                .find_by_id(shop_id, customer_id)
                .await?
                .map(|customer| customer.shopify_customer_id));
        }

        if trimmed.chars().all(|character| character.is_ascii_digit()) {
            return Ok(Some(format!("gid://shopify/Customer/{trimmed}")));
        }

        Ok(Some(trimmed.to_owned()))
    }
}

fn parse_datetime(value: Option<&str>) -> Option<DateTime<Utc>> {
    value.and_then(|value| {
        DateTime::parse_from_rfc3339(value)
            .map(|parsed| parsed.with_timezone(&Utc))
            .ok()
    })
}

fn customer_upsert_record(
    shop_id: Uuid,
    node: &ShopifyCustomerNode,
) -> ApiResult<UpsertCustomerRecord> {
    Ok(UpsertCustomerRecord {
        shop_id,
        shopify_customer_id: node.id.clone(),
        email: node.email.clone(),
        first_name: None,
        last_name: None,
        phone: None,
        accepts_marketing: false,
        tags: vec![],
        order_count: 0,
        total_spent_amount: None,
        total_spent_currency_code: None,
        default_address: serde_json::json!({}),
        customer_payload: serde_json::to_value(node)
            .map_err(|error| ApiError::Internal(error.into()))?,
        last_seen_at: parse_datetime(node.updated_at.as_deref()),
        shopify_updated_at: parse_datetime(node.updated_at.as_deref()),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use uuid::Uuid;

    use shared_shopify::ShopifyCustomerNode;

    use super::customer_upsert_record;

    #[test]
    fn customer_sync_keeps_only_email_for_privacy() {
        let customer = ShopifyCustomerNode {
            id: "gid://shopify/Customer/1".to_owned(),
            email: Some("customer@example.com".to_owned()),
            updated_at: Some("2026-03-10T12:00:00Z".to_owned()),
        };

        let record = customer_upsert_record(Uuid::nil(), &customer).expect("customer record");

        assert_eq!(record.email.as_deref(), Some("customer@example.com"));
        assert_eq!(record.first_name, None);
        assert_eq!(record.last_name, None);
        assert_eq!(record.phone, None);
        assert!(!record.accepts_marketing);
        assert!(record.tags.is_empty());
        assert_eq!(record.order_count, 0);
        assert_eq!(record.total_spent_amount, None);
        assert_eq!(record.total_spent_currency_code, None);
        assert_eq!(record.default_address, json!({}));
    }
}
