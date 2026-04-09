mod auth;
mod client;
mod token;
mod topics;

pub use auth::{
    build_authorize_url, extract_query_value, generate_state_token, normalize_query_for_hmac,
    validate_shop_domain, verify_query_hmac, verify_webhook_hmac,
};
pub use client::{
    AccessTokenGrant, Connection, Edge, GraphqlWebhookRegistration, PageInfo, ShopifyAdminApiError,
    ShopifyClient, ShopifyCollectionNode, ShopifyCustomerNode, ShopifyCustomersPage,
    ShopifyGraphqlError, ShopifyImageNode, ShopifyMetafieldNode, ShopifyProductNode,
    ShopifyProductVariantNode, ShopifyProductsPage, ShopifySelectedOptionNode,
    ShopifyTaxonomyCategoryNode, ShopifyWebhookRegistrationError,
};
pub use token::{AccessTokenCipher, AesGcmAccessTokenCipher};
pub use topics::WebhookTopic;

use shared_config::ShopifyConfig;

pub fn normalized_scopes(config: &ShopifyConfig) -> Vec<String> {
    config
        .scopes
        .iter()
        .map(|scope| scope.trim().to_owned())
        .filter(|scope| !scope.is_empty())
        .collect()
}
