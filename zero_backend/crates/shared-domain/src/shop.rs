use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fmt, str::FromStr};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ShopStatus {
    Installing,
    Active,
    Suspended,
    Uninstalled,
}

impl ShopStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Installing => "installing",
            Self::Active => "active",
            Self::Suspended => "suspended",
            Self::Uninstalled => "uninstalled",
        }
    }
}

impl fmt::Display for ShopStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for ShopStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "installing" => Ok(Self::Installing),
            "active" => Ok(Self::Active),
            "suspended" => Ok(Self::Suspended),
            "uninstalled" => Ok(Self::Uninstalled),
            other => Err(format!("unsupported shop status `{other}`")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shop {
    pub id: Uuid,
    pub shop_domain: String,
    pub shopify_shop_id: Option<String>,
    pub status: ShopStatus,
    pub shop_name: Option<String>,
    pub shop_email: Option<String>,
    pub shop_owner_name: Option<String>,
    pub timezone: Option<String>,
    pub currency_code: Option<String>,
    pub locale: Option<String>,
    pub shopify_plan_name: Option<String>,
    pub access_token_encrypted: Option<String>,
    pub scopes: Vec<String>,
    pub installation_payload: Value,
    pub settings: Value,
    pub installed_at: DateTime<Utc>,
    pub uninstalled_at: Option<DateTime<Utc>>,
    pub last_catalog_sync_at: Option<DateTime<Utc>>,
    pub last_customer_sync_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
