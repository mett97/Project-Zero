use rocket::form::FromForm;
use serde::Serialize;

use crate::services::{BeginInstallParams, CallbackValidationParams};

#[derive(Debug, Clone, FromForm)]
pub struct ShopifyInstallQuery {
    pub shop: String,
}

impl From<ShopifyInstallQuery> for BeginInstallParams {
    fn from(value: ShopifyInstallQuery) -> Self {
        Self {
            shop_domain: value.shop,
        }
    }
}

#[derive(Debug, Clone, FromForm)]
pub struct ShopifyCallbackQuery {
    pub shop: String,
    pub code: String,
    pub hmac: String,
    pub state: String,
    pub host: Option<String>,
    pub timestamp: Option<String>,
}

impl From<ShopifyCallbackQuery> for CallbackValidationParams {
    fn from(value: ShopifyCallbackQuery) -> Self {
        Self {
            shop_domain: value.shop,
            code: value.code,
            state: value.state,
            host: value.host,
            timestamp: value.timestamp,
        }
    }
}

#[derive(Debug, Clone, FromForm)]
pub struct ShopifyThemeEditorQuery {
    pub shop: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct WebhookAckResponse {
    pub accepted: bool,
    pub duplicate: bool,
}
