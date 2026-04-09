use chrono::{DateTime, Utc};
use rocket::form::FromForm;
use serde::{Deserialize, Serialize};
use shared_domain::Customer;
use uuid::Uuid;

use crate::{
    error::{ApiError, ApiResult},
    models::common::{normalize_limit, trim_to_option},
    services::{EnqueuedJob, ListCustomersParams},
};

#[derive(Debug, Clone, Deserialize, FromForm)]
pub struct CustomerListQuery {
    pub limit: Option<i64>,
}

impl CustomerListQuery {
    pub fn into_params(self, shop_id: Uuid) -> ApiResult<ListCustomersParams> {
        Ok(ListCustomersParams {
            shop_id,
            limit: normalize_limit(self.limit)?,
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct CustomerLookupRequest {
    pub customer_id: Option<String>,
    pub customer_reference: Option<String>,
    pub shopify_customer_id: Option<String>,
}

impl CustomerLookupRequest {
    pub fn into_lookup(self) -> ApiResult<CustomerLookupKey> {
        if let Some(customer_id) = trim_to_option(self.customer_id) {
            return customer_id
                .parse::<Uuid>()
                .map(CustomerLookupKey::CustomerId)
                .map_err(|_| ApiError::validation("invalid customer_id"));
        }

        if let Some(shopify_customer_id) = trim_to_option(self.shopify_customer_id)
            .and_then(|value| normalize_shopify_customer_reference(&value))
        {
            return Ok(CustomerLookupKey::ShopifyCustomerId(shopify_customer_id));
        }

        if let Some(customer_reference) = trim_to_option(self.customer_reference) {
            if let Ok(customer_id) = customer_reference.parse::<Uuid>() {
                return Ok(CustomerLookupKey::CustomerId(customer_id));
            }

            if let Some(shopify_customer_id) =
                normalize_shopify_customer_reference(&customer_reference)
            {
                return Ok(CustomerLookupKey::ShopifyCustomerId(shopify_customer_id));
            }

            return Err(ApiError::validation(
                "customer_reference must be a customer UUID or Shopify customer reference",
            ));
        }

        Err(ApiError::validation(
            "customer_id, customer_reference or shopify_customer_id is required",
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CustomerLookupKey {
    CustomerId(Uuid),
    ShopifyCustomerId(String),
}

#[derive(Debug, Clone, Deserialize)]
pub struct CustomerSyncRequest {
    pub customer_reference: Option<String>,
}

impl CustomerSyncRequest {
    pub fn normalized_reference(&self) -> Option<String> {
        trim_to_option(self.customer_reference.clone())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CustomerResponse {
    pub id: Uuid,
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
    pub last_seen_at: Option<DateTime<Utc>>,
    pub shopify_updated_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<Customer> for CustomerResponse {
    fn from(value: Customer) -> Self {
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
            last_seen_at: value.last_seen_at,
            shopify_updated_at: value.shopify_updated_at,
            created_at: value.created_at,
            updated_at: value.updated_at,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CustomerSyncEnqueuedResponse {
    pub job_id: Uuid,
    pub queue_name: String,
    pub job_type: String,
    pub correlation_id: String,
    pub enqueued_at: DateTime<Utc>,
}

impl From<EnqueuedJob> for CustomerSyncEnqueuedResponse {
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

fn normalize_shopify_customer_reference(value: &str) -> Option<String> {
    let normalized = value.trim();
    if normalized.is_empty() {
        return None;
    }

    if normalized.starts_with("gid://shopify/Customer/") {
        return Some(normalized.to_owned());
    }

    if normalized
        .chars()
        .all(|character| character.is_ascii_digit())
    {
        return Some(format!("gid://shopify/Customer/{normalized}"));
    }

    None
}

#[cfg(test)]
mod tests {
    use super::{CustomerLookupKey, CustomerLookupRequest, CustomerSyncRequest};
    use uuid::Uuid;

    #[test]
    fn customer_lookup_accepts_internal_id() {
        let customer_id = Uuid::new_v4();
        let lookup = CustomerLookupRequest {
            customer_id: Some(customer_id.to_string()),
            customer_reference: None,
            shopify_customer_id: None,
        }
        .into_lookup()
        .expect("customer id should parse");

        assert_eq!(lookup, CustomerLookupKey::CustomerId(customer_id));
    }

    #[test]
    fn customer_lookup_normalizes_numeric_shopify_id() {
        let lookup = CustomerLookupRequest {
            customer_id: None,
            customer_reference: Some("12345".to_owned()),
            shopify_customer_id: None,
        }
        .into_lookup()
        .expect("shopify id should parse");

        assert_eq!(
            lookup,
            CustomerLookupKey::ShopifyCustomerId("gid://shopify/Customer/12345".to_owned())
        );
    }

    #[test]
    fn customer_sync_normalizes_blank_reference_to_none() {
        assert_eq!(
            CustomerSyncRequest {
                customer_reference: Some("   ".to_owned()),
            }
            .normalized_reference(),
            None
        );
    }
}
