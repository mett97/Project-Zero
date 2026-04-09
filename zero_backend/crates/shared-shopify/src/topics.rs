use std::{fmt, str::FromStr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WebhookTopic {
    AppUninstalled,
    ProductsCreate,
    ProductsUpdate,
    ProductsDelete,
    CustomersCreate,
    CustomersUpdate,
}

impl WebhookTopic {
    pub const REQUIRED_TOPICS: [Self; 6] = [
        Self::AppUninstalled,
        Self::ProductsCreate,
        Self::ProductsUpdate,
        Self::ProductsDelete,
        Self::CustomersCreate,
        Self::CustomersUpdate,
    ];

    pub fn as_path(&self) -> &'static str {
        match self {
            Self::AppUninstalled => "app/uninstalled",
            Self::ProductsCreate => "products/create",
            Self::ProductsUpdate => "products/update",
            Self::ProductsDelete => "products/delete",
            Self::CustomersCreate => "customers/create",
            Self::CustomersUpdate => "customers/update",
        }
    }

    pub fn as_graphql_topic(&self) -> &'static str {
        match self {
            Self::AppUninstalled => "APP_UNINSTALLED",
            Self::ProductsCreate => "PRODUCTS_CREATE",
            Self::ProductsUpdate => "PRODUCTS_UPDATE",
            Self::ProductsDelete => "PRODUCTS_DELETE",
            Self::CustomersCreate => "CUSTOMERS_CREATE",
            Self::CustomersUpdate => "CUSTOMERS_UPDATE",
        }
    }
}

impl fmt::Display for WebhookTopic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_path())
    }
}

impl FromStr for WebhookTopic {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "app/uninstalled" => Ok(Self::AppUninstalled),
            "APP_UNINSTALLED" => Ok(Self::AppUninstalled),
            "products/create" => Ok(Self::ProductsCreate),
            "PRODUCTS_CREATE" => Ok(Self::ProductsCreate),
            "products/update" => Ok(Self::ProductsUpdate),
            "PRODUCTS_UPDATE" => Ok(Self::ProductsUpdate),
            "products/delete" => Ok(Self::ProductsDelete),
            "PRODUCTS_DELETE" => Ok(Self::ProductsDelete),
            "customers/create" => Ok(Self::CustomersCreate),
            "CUSTOMERS_CREATE" => Ok(Self::CustomersCreate),
            "customers/update" => Ok(Self::CustomersUpdate),
            "CUSTOMERS_UPDATE" => Ok(Self::CustomersUpdate),
            other => Err(format!("unsupported webhook topic `{other}`")),
        }
    }
}
