use crate::{
    error::{ApiError, ApiResult},
    guards::{RawQueryString, ShopifyWebhookHeaders},
    models::{
        ShopifyCallbackQuery, ShopifyInstallQuery, ShopifyThemeEditorQuery, WebhookAckResponse,
    },
    services::security::{enforce_auth_bucket, enforce_webhook_bucket},
    state::ApiState,
};
use rocket::{
    data::ToByteUnit,
    http::Status,
    response::{status, Redirect},
    serde::json::Json,
    Data, State,
};
use shared_shopify::{validate_shop_domain, WebhookTopic};
use std::path::PathBuf;
use url::Url;

#[get("/auth/shopify/install?<query..>")]
pub async fn install(
    state: &State<ApiState>,
    raw_query: RawQueryString,
    query: ShopifyInstallQuery,
) -> ApiResult<Redirect> {
    enforce_auth_bucket(state.inner(), &query.shop).await?;
    let services = services(state)?;
    let authorization_url = services
        .shopify_auth
        .begin_installation(query.into(), &raw_query.0)
        .await?;

    Ok(Redirect::to(authorization_url))
}

#[get("/auth/shopify/callback?<query..>")]
pub async fn callback(
    state: &State<ApiState>,
    raw_query: RawQueryString,
    query: ShopifyCallbackQuery,
) -> ApiResult<Redirect> {
    enforce_auth_bucket(state.inner(), &query.shop).await?;
    let services = services(state)?;
    let provided_hmac = query.hmac.clone();
    let validated = services
        .shopify_auth
        .validate_callback(query.into(), &raw_query.0, &provided_hmac)
        .await?;
    let completed = services
        .shopify_auth
        .complete_installation(validated)
        .await?;

    Ok(Redirect::to(completed.redirect_url))
}

#[get("/auth/shopify/theme-editor/app-embed?<query..>")]
pub async fn theme_editor_app_embed(
    state: &State<ApiState>,
    query: ShopifyThemeEditorQuery,
) -> ApiResult<Redirect> {
    let normalized_shop = normalize_shop_domain(&query.shop)?;
    let config = &state.config.shopify;
    let activation_id = format!(
        "{}/{}",
        config
            .theme_extension_id
            .as_deref()
            .unwrap_or(&config.api_key),
        config.theme_embed_handle
    );
    let target = build_theme_editor_app_embed_url(&normalized_shop, &activation_id)?;

    Ok(Redirect::to(target))
}

#[post("/auth/shopify/webhooks/<topic..>", data = "<data>")]
pub async fn receive_webhook(
    state: &State<ApiState>,
    topic: PathBuf,
    headers: ShopifyWebhookHeaders,
    data: Data<'_>,
) -> ApiResult<status::Custom<Json<WebhookAckResponse>>> {
    receive_webhook_request(state, Some(topic), headers, data).await
}

#[post("/auth/shopify/webhooks", data = "<data>")]
pub async fn receive_webhook_root(
    state: &State<ApiState>,
    headers: ShopifyWebhookHeaders,
    data: Data<'_>,
) -> ApiResult<status::Custom<Json<WebhookAckResponse>>> {
    receive_webhook_request(state, None, headers, data).await
}

fn services(state: &State<ApiState>) -> ApiResult<&crate::services::ServiceContainer> {
    state
        .services
        .as_ref()
        .ok_or_else(|| ApiError::DependencyUnavailable("services not initialized".to_owned()))
}

fn normalize_shop_domain(shop_domain: &str) -> ApiResult<String> {
    let normalized = shop_domain.trim().to_ascii_lowercase();
    if !validate_shop_domain(&normalized) {
        return Err(ApiError::validation("invalid Shopify shop domain"));
    }
    Ok(normalized)
}

fn build_theme_editor_app_embed_url(shop_domain: &str, activation_id: &str) -> ApiResult<String> {
    let mut url = Url::parse(&format!(
        "https://{shop_domain}/admin/themes/current/editor"
    ))
    .map_err(|error| ApiError::validation(error.to_string()))?;

    url.query_pairs_mut()
        .append_pair("context", "apps")
        .append_pair("template", "index")
        .append_pair("activateAppId", activation_id);

    Ok(url.to_string())
}

async fn receive_webhook_request(
    state: &State<ApiState>,
    topic_path: Option<PathBuf>,
    headers: ShopifyWebhookHeaders,
    data: Data<'_>,
) -> ApiResult<status::Custom<Json<WebhookAckResponse>>> {
    enforce_webhook_bucket(state.inner(), &headers.shop_domain).await?;
    let services = services(state)?;
    let topic = parse_webhook_topic(topic_path, headers.topic.as_deref())?;
    let body = data
        .open(2.mebibytes())
        .into_bytes()
        .await
        .map_err(|error| ApiError::validation(error.to_string()))?;

    if !body.is_complete() {
        return Err(ApiError::validation("webhook payload exceeded size limit"));
    }

    let acknowledgement = services
        .webhooks
        .handle_incoming(crate::services::IncomingWebhookRequest {
            topic,
            topic_header: headers.topic,
            shop_domain: headers.shop_domain,
            webhook_id: headers.webhook_id,
            hmac: headers.hmac,
            raw_body: body.into_inner(),
        })
        .await?;

    Ok(status::Custom(
        Status::Ok,
        Json(WebhookAckResponse {
            accepted: true,
            duplicate: acknowledgement.duplicate,
        }),
    ))
}

fn parse_webhook_topic(
    topic_path: Option<PathBuf>,
    topic_header: Option<&str>,
) -> ApiResult<WebhookTopic> {
    if let Some(topic_path) = topic_path {
        let topic = topic_path
            .iter()
            .map(|segment| segment.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        return topic.parse::<WebhookTopic>().map_err(ApiError::validation);
    }

    let topic_header =
        topic_header.ok_or_else(|| ApiError::validation("missing x-shopify-topic"))?;
    topic_header
        .parse::<WebhookTopic>()
        .map_err(ApiError::validation)
}
