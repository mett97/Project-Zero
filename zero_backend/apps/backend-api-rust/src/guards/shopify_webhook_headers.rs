use rocket::{
    http::Status,
    request::{FromRequest, Outcome, Request},
};

#[derive(Debug, Clone)]
pub struct ShopifyWebhookHeaders {
    pub hmac: String,
    pub shop_domain: String,
    pub topic: Option<String>,
    pub webhook_id: Option<String>,
}

#[rocket::async_trait]
impl<'r> FromRequest<'r> for ShopifyWebhookHeaders {
    type Error = &'static str;

    async fn from_request(request: &'r Request<'_>) -> Outcome<Self, Self::Error> {
        let headers = request.headers();

        let Some(hmac) = headers.get_one("x-shopify-hmac-sha256") else {
            return Outcome::Error((Status::BadRequest, "missing x-shopify-hmac-sha256"));
        };
        let Some(shop_domain) = headers.get_one("x-shopify-shop-domain") else {
            return Outcome::Error((Status::BadRequest, "missing x-shopify-shop-domain"));
        };

        Outcome::Success(Self {
            hmac: hmac.to_owned(),
            shop_domain: shop_domain.to_owned(),
            topic: headers.get_one("x-shopify-topic").map(str::to_owned),
            webhook_id: headers.get_one("x-shopify-webhook-id").map(str::to_owned),
        })
    }
}
