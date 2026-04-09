use anyhow::{anyhow, Result};
use reqwest::header::{HeaderMap, HeaderValue, CONTENT_TYPE};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use shared_config::ShopifyConfig;
use std::time::Duration;
use thiserror::Error;

use crate::WebhookTopic;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AccessTokenGrant {
    pub access_token: String,
    pub scope: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GraphqlWebhookRegistration {
    pub id: String,
    pub topic: String,
    pub uri: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ShopifyProductsPage {
    pub items: Vec<ShopifyProductNode>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ShopifyCustomersPage {
    pub items: Vec<ShopifyCustomerNode>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShopifyProductNode {
    pub id: String,
    pub title: String,
    pub handle: String,
    pub description_html: String,
    pub vendor: Option<String>,
    pub product_type: Option<String>,
    pub tags: Vec<String>,
    pub status: String,
    pub updated_at: Option<String>,
    pub online_store_url: Option<String>,
    pub featured_image: Option<ShopifyImageNode>,
    pub category: Option<ShopifyTaxonomyCategoryNode>,
    pub metafields: Connection<ShopifyMetafieldNode>,
    pub collections: Connection<ShopifyCollectionNode>,
    pub variants: Connection<ShopifyProductVariantNode>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShopifyProductVariantNode {
    pub id: String,
    pub title: String,
    pub sku: Option<String>,
    pub barcode: Option<String>,
    pub price: Option<String>,
    pub compare_at_price: Option<String>,
    pub available_for_sale: bool,
    pub inventory_quantity: Option<i32>,
    pub image: Option<ShopifyImageNode>,
    pub updated_at: Option<String>,
    pub selected_options: Vec<ShopifySelectedOptionNode>,
    pub metafields: Connection<ShopifyMetafieldNode>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShopifyCollectionNode {
    pub id: String,
    pub title: String,
    pub handle: Option<String>,
    pub description_html: Option<String>,
    pub updated_at: Option<String>,
    pub image: Option<ShopifyImageNode>,
    pub rule_set: Option<Value>,
    pub metafields: Connection<ShopifyMetafieldNode>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ShopifyImageNode {
    pub url: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ShopifyTaxonomyCategoryNode {
    pub name: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ShopifySelectedOptionNode {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ShopifyMetafieldNode {
    pub namespace: String,
    pub key: String,
    pub value: String,
    #[serde(rename = "type")]
    pub value_type: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShopifyCustomerNode {
    pub id: String,
    pub email: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ShopifyGraphqlError {
    pub message: String,
}

#[derive(Debug, Clone, Error)]
#[error("{message}")]
pub struct ShopifyWebhookRegistrationError {
    pub message: String,
}

#[derive(Debug, Error)]
pub enum ShopifyAdminApiError {
    #[error("shopify request failed with status {status}: {body}")]
    Http { status: u16, body: String },
    #[error("shopify graphql returned errors: {0}")]
    GraphqlErrors(String),
    #[error("shopify graphql returned user errors: {0}")]
    GraphqlUserErrors(String),
    #[error(transparent)]
    Transport(#[from] reqwest::Error),
    #[error(transparent)]
    Parse(#[from] serde_json::Error),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageInfo {
    pub has_next_page: bool,
    pub end_cursor: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Connection<T> {
    pub edges: Vec<Edge<T>>,
    pub page_info: PageInfo,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Edge<T> {
    pub cursor: String,
    pub node: T,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GraphqlResponse<T> {
    data: Option<T>,
    errors: Option<Vec<ShopifyGraphqlError>>,
}

#[derive(Debug, Deserialize)]
struct ProductsResponseData {
    products: Connection<ShopifyProductNode>,
}

#[derive(Debug, Deserialize)]
struct ProductResponseData {
    product: Option<ShopifyProductNode>,
}

#[derive(Debug, Deserialize)]
struct CustomersResponseData {
    customers: Connection<ShopifyCustomerNode>,
}

#[derive(Debug, Deserialize)]
struct CustomerResponseData {
    customer: Option<ShopifyCustomerNode>,
}

#[derive(Clone)]
pub struct ShopifyClient {
    http_client: reqwest::Client,
    api_key: String,
    api_secret: String,
    admin_api_version: String,
    retry_max_attempts: usize,
    retry_base_delay_ms: u64,
}

impl ShopifyClient {
    pub fn new(config: &ShopifyConfig) -> Result<Self> {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));

        Ok(Self {
            http_client: reqwest::Client::builder()
                .default_headers(headers)
                .timeout(Duration::from_millis(config.admin_request_timeout_ms))
                .build()?,
            api_key: config.api_key.clone(),
            api_secret: config.api_secret.clone(),
            admin_api_version: config.admin_api_version.clone(),
            retry_max_attempts: config.admin_retry_max_attempts.max(1),
            retry_base_delay_ms: config.admin_retry_base_delay_ms.max(50),
        })
    }

    pub async fn exchange_access_token(
        &self,
        shop_domain: &str,
        code: &str,
    ) -> Result<AccessTokenGrant, ShopifyAdminApiError> {
        let payload = json!({
            "client_id": self.api_key,
            "client_secret": self.api_secret,
            "code": code,
        });
        let url = format!("https://{shop_domain}/admin/oauth/access_token");

        let response = self
            .send_with_retry(
                || self.http_client.post(&url).json(&payload).build(),
                "exchange_access_token",
            )
            .await?;

        parse_json_response(response).await
    }

    pub async fn register_webhook(
        &self,
        shop_domain: &str,
        access_token: &str,
        topic: WebhookTopic,
        callback_url: &str,
    ) -> Result<GraphqlWebhookRegistration, ShopifyAdminApiError> {
        let query = r#"
            mutation webhookSubscriptionCreate($topic: WebhookSubscriptionTopic!, $webhookSubscription: WebhookSubscriptionInput!) {
                webhookSubscriptionCreate(topic: $topic, webhookSubscription: $webhookSubscription) {
                    userErrors {
                        field
                        message
                    }
                    webhookSubscription {
                        id
                        topic
                        uri
                    }
                }
            }
        "#;
        let payload = json!({
            "query": query,
            "variables": {
                "topic": topic.as_graphql_topic(),
                "webhookSubscription": {
                    "uri": callback_url,
                    "format": "JSON"
                }
            }
        });

        let value = self
            .send_graphql_value(shop_domain, access_token, payload, "register_webhook")
            .await?;
        let user_errors = value["data"]["webhookSubscriptionCreate"]["userErrors"]
            .as_array()
            .cloned()
            .unwrap_or_default();

        if !user_errors.is_empty() {
            let messages = user_errors
                .iter()
                .filter_map(|error| error["message"].as_str())
                .collect::<Vec<_>>()
                .join(", ");

            return Err(ShopifyAdminApiError::GraphqlUserErrors(messages));
        }

        let subscription =
            value["data"]["webhookSubscriptionCreate"]["webhookSubscription"].clone();
        if subscription.is_null() {
            return Err(ShopifyAdminApiError::Other(anyhow!(
                "shopify webhook registration returned no subscription"
            )));
        }

        serde_json::from_value(subscription).map_err(Into::into)
    }

    pub async fn fetch_products_page(
        &self,
        shop_domain: &str,
        access_token: &str,
        after_cursor: Option<&str>,
        page_size: usize,
    ) -> Result<ShopifyProductsPage, ShopifyAdminApiError> {
        let query = r#"
            query ProductsPage($first: Int!, $after: String) {
                products(first: $first, after: $after, sortKey: UPDATED_AT) {
                    pageInfo {
                        hasNextPage
                        endCursor
                    }
                    edges {
                        cursor
                        node {
                            id
                            title
                            handle
                            descriptionHtml
                            vendor
                            productType
                            tags
                            status
                            updatedAt
                            onlineStoreUrl
                            featuredImage {
                                url
                            }
                            category {
                                name
                            }
                            metafields(first: 50) {
                                pageInfo {
                                    hasNextPage
                                    endCursor
                                }
                                edges {
                                    cursor
                                    node {
                                        namespace
                                        key
                                        value
                                        type
                                    }
                                }
                            }
                            collections(first: 50) {
                                pageInfo {
                                    hasNextPage
                                    endCursor
                                }
                                edges {
                                    cursor
                                    node {
                                        id
                                        title
                                        handle
                                        descriptionHtml
                                        updatedAt
                                        image {
                                            url
                                        }
                                        ruleSet {
                                            appliedDisjunctively
                                        }
                                        metafields(first: 50) {
                                            pageInfo {
                                                hasNextPage
                                                endCursor
                                            }
                                            edges {
                                                cursor
                                                node {
                                                    namespace
                                                    key
                                                    value
                                                    type
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            variants(first: 100) {
                                pageInfo {
                                    hasNextPage
                                    endCursor
                                }
                                edges {
                                    cursor
                                    node {
                                        id
                                        title
                                        sku
                                        barcode
                                        price
                                        compareAtPrice
                                        availableForSale
                                        inventoryQuantity
                                        updatedAt
                                        selectedOptions {
                                            name
                                            value
                                        }
                                        image {
                                            url
                                        }
                                        metafields(first: 50) {
                                            pageInfo {
                                                hasNextPage
                                                endCursor
                                            }
                                            edges {
                                                cursor
                                                node {
                                                    namespace
                                                    key
                                                    value
                                                    type
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        "#;

        let payload = json!({
            "query": query,
            "variables": {
                "first": page_size as i64,
                "after": after_cursor,
            }
        });
        let data: ProductsResponseData = self
            .send_graphql(shop_domain, access_token, payload, "fetch_products_page")
            .await?;

        Ok(connection_to_page(data.products).into())
    }

    pub async fn fetch_product(
        &self,
        shop_domain: &str,
        access_token: &str,
        product_gid: &str,
    ) -> Result<Option<ShopifyProductNode>, ShopifyAdminApiError> {
        let query = r#"
            query ProductById($id: ID!) {
                product(id: $id) {
                    id
                    title
                    handle
                    descriptionHtml
                    vendor
                    productType
                    tags
                    status
                    updatedAt
                    onlineStoreUrl
                    featuredImage {
                        url
                    }
                    category {
                        name
                    }
                    metafields(first: 50) {
                        pageInfo {
                            hasNextPage
                            endCursor
                        }
                        edges {
                            cursor
                            node {
                                namespace
                                key
                                value
                                type
                            }
                        }
                    }
                    collections(first: 50) {
                        pageInfo {
                            hasNextPage
                            endCursor
                        }
                        edges {
                            cursor
                            node {
                                id
                                title
                                handle
                                descriptionHtml
                                updatedAt
                                image {
                                    url
                                }
                                ruleSet {
                                    appliedDisjunctively
                                }
                                metafields(first: 50) {
                                    pageInfo {
                                        hasNextPage
                                        endCursor
                                    }
                                    edges {
                                        cursor
                                        node {
                                            namespace
                                            key
                                            value
                                            type
                                        }
                                    }
                                }
                            }
                        }
                    }
                    variants(first: 100) {
                        pageInfo {
                            hasNextPage
                            endCursor
                        }
                        edges {
                            cursor
                            node {
                                id
                                title
                                sku
                                barcode
                                price
                                compareAtPrice
                                availableForSale
                                inventoryQuantity
                                updatedAt
                                selectedOptions {
                                    name
                                    value
                                }
                                image {
                                    url
                                }
                                metafields(first: 50) {
                                    pageInfo {
                                        hasNextPage
                                        endCursor
                                    }
                                    edges {
                                        cursor
                                        node {
                                            namespace
                                            key
                                            value
                                            type
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        "#;

        let payload = json!({
            "query": query,
            "variables": {
                "id": product_gid,
            }
        });
        let data: ProductResponseData = self
            .send_graphql(shop_domain, access_token, payload, "fetch_product")
            .await?;

        Ok(data.product)
    }

    pub async fn fetch_customers_page(
        &self,
        shop_domain: &str,
        access_token: &str,
        after_cursor: Option<&str>,
        page_size: usize,
    ) -> Result<ShopifyCustomersPage, ShopifyAdminApiError> {
        let query = r#"
            query CustomersPage($first: Int!, $after: String) {
                customers(first: $first, after: $after, sortKey: UPDATED_AT) {
                    pageInfo {
                        hasNextPage
                        endCursor
                    }
                    edges {
                        cursor
                        node {
                            id
                            email
                            updatedAt
                        }
                    }
                }
            }
        "#;

        let payload = json!({
            "query": query,
            "variables": {
                "first": page_size as i64,
                "after": after_cursor,
            }
        });
        let data: CustomersResponseData = self
            .send_graphql(shop_domain, access_token, payload, "fetch_customers_page")
            .await?;

        Ok(connection_to_page(data.customers).into())
    }

    pub async fn fetch_customer(
        &self,
        shop_domain: &str,
        access_token: &str,
        customer_gid: &str,
    ) -> Result<Option<ShopifyCustomerNode>, ShopifyAdminApiError> {
        let query = r#"
            query CustomerById($id: ID!) {
                customer(id: $id) {
                    id
                    email
                    updatedAt
                }
            }
        "#;

        let payload = json!({
            "query": query,
            "variables": {
                "id": customer_gid,
            }
        });
        let data: CustomerResponseData = self
            .send_graphql(shop_domain, access_token, payload, "fetch_customer")
            .await?;

        Ok(data.customer)
    }

    async fn send_graphql<T>(
        &self,
        shop_domain: &str,
        access_token: &str,
        payload: Value,
        operation: &'static str,
    ) -> Result<T, ShopifyAdminApiError>
    where
        T: DeserializeOwned,
    {
        let response = self
            .send_with_retry(
                || {
                    self.http_client
                        .post(self.graphql_url(shop_domain))
                        .header("X-Shopify-Access-Token", access_token)
                        .json(&payload)
                        .build()
                },
                operation,
            )
            .await?;

        parse_graphql_response(response).await
    }

    async fn send_graphql_value(
        &self,
        shop_domain: &str,
        access_token: &str,
        payload: Value,
        operation: &'static str,
    ) -> Result<Value, ShopifyAdminApiError> {
        let response = self
            .send_with_retry(
                || {
                    self.http_client
                        .post(self.graphql_url(shop_domain))
                        .header("X-Shopify-Access-Token", access_token)
                        .json(&payload)
                        .build()
                },
                operation,
            )
            .await?;

        parse_value_response(response).await
    }

    fn graphql_url(&self, shop_domain: &str) -> String {
        format!(
            "https://{shop_domain}/admin/api/{}/graphql.json",
            self.admin_api_version
        )
    }

    async fn send_with_retry<F>(
        &self,
        mut request_builder: F,
        operation: &'static str,
    ) -> Result<reqwest::Response, ShopifyAdminApiError>
    where
        F: FnMut() -> Result<reqwest::Request, reqwest::Error>,
    {
        let mut attempt = 0usize;

        loop {
            let request = request_builder()?;
            let outcome = self.http_client.execute(request).await;

            match outcome {
                Ok(response) if response.status().is_success() => return Ok(response),
                Ok(response) if should_retry_status(response.status().as_u16()) => {
                    attempt += 1;
                    if attempt >= self.retry_max_attempts {
                        return Err(http_error(response).await);
                    }

                    tracing::warn!(
                        operation,
                        attempt,
                        status = response.status().as_u16(),
                        "retrying shopify request after transient status"
                    );
                    tokio::time::sleep(Duration::from_millis(
                        self.retry_base_delay_ms * 2_u64.saturating_pow((attempt - 1) as u32),
                    ))
                    .await;
                }
                Ok(response) => return Err(http_error(response).await),
                Err(error) => {
                    attempt += 1;
                    if attempt >= self.retry_max_attempts
                        || (!error.is_timeout() && !error.is_connect())
                    {
                        return Err(ShopifyAdminApiError::Transport(error));
                    }

                    tracing::warn!(
                        operation,
                        attempt,
                        "retrying shopify request after transport error"
                    );
                    tokio::time::sleep(Duration::from_millis(
                        self.retry_base_delay_ms * 2_u64.saturating_pow((attempt - 1) as u32),
                    ))
                    .await;
                }
            }
        }
    }
}

fn connection_to_page<T>(connection: Connection<T>) -> ShopifyPage<T> {
    ShopifyPage {
        items: connection.edges.into_iter().map(|edge| edge.node).collect(),
        next_cursor: connection
            .page_info
            .has_next_page
            .then_some(connection.page_info.end_cursor)
            .flatten(),
    }
}

type ShopifyPage<T> = Page<T>;

#[derive(Debug, Clone)]
struct Page<T> {
    items: Vec<T>,
    next_cursor: Option<String>,
}

impl From<Page<ShopifyProductNode>> for ShopifyProductsPage {
    fn from(value: Page<ShopifyProductNode>) -> Self {
        Self {
            items: value.items,
            next_cursor: value.next_cursor,
        }
    }
}

impl From<Page<ShopifyCustomerNode>> for ShopifyCustomersPage {
    fn from(value: Page<ShopifyCustomerNode>) -> Self {
        Self {
            items: value.items,
            next_cursor: value.next_cursor,
        }
    }
}

fn should_retry_status(status: u16) -> bool {
    status == 429 || (500..=599).contains(&status)
}

async fn http_error(response: reqwest::Response) -> ShopifyAdminApiError {
    let status = response.status().as_u16();
    let body = response
        .text()
        .await
        .unwrap_or_else(|_| "<empty>".to_owned());
    ShopifyAdminApiError::Http { status, body }
}

async fn parse_json_response<T>(response: reqwest::Response) -> Result<T, ShopifyAdminApiError>
where
    T: for<'de> Deserialize<'de>,
{
    let body = response.text().await?;
    serde_json::from_str(&body).map_err(Into::into)
}

async fn parse_graphql_response<T>(response: reqwest::Response) -> Result<T, ShopifyAdminApiError>
where
    T: DeserializeOwned,
{
    let body = response.text().await?;
    let payload: GraphqlResponse<T> = serde_json::from_str(&body)?;

    if let Some(errors) = payload.errors {
        let message = errors
            .iter()
            .map(|error| error.message.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(ShopifyAdminApiError::GraphqlErrors(message));
    }

    payload.data.ok_or_else(|| {
        ShopifyAdminApiError::Other(anyhow!("shopify graphql response missing data"))
    })
}

async fn parse_value_response(response: reqwest::Response) -> Result<Value, ShopifyAdminApiError> {
    let body = response.text().await?;
    let value: Value = serde_json::from_str(&body)?;

    if let Some(errors) = value["errors"].as_array() {
        let message = errors
            .iter()
            .filter_map(|error| error["message"].as_str())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(ShopifyAdminApiError::GraphqlErrors(message));
    }

    Ok(value)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::Connection;

    #[test]
    fn connection_deserializes_shopify_page_info() {
        let payload = json!({
            "edges": [],
            "pageInfo": {
                "hasNextPage": true,
                "endCursor": "cursor-1"
            }
        });

        let connection: Connection<serde_json::Value> =
            serde_json::from_value(payload).expect("connection should deserialize");

        assert!(connection.page_info.has_next_page);
        assert_eq!(connection.page_info.end_cursor.as_deref(), Some("cursor-1"));
    }
}
