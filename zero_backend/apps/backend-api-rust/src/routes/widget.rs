use chrono::Utc;
use rocket::{
    response::{
        content::RawHtml,
        stream::{Event, EventStream},
    },
    serde::json::Json,
    tokio::{
        select,
        time::{interval, Duration, MissedTickBehavior},
    },
    Shutdown, State,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use shared_shopify::validate_shop_domain;
use uuid::Uuid;

use crate::{
    error::{ApiError, ApiResult},
    guards::{ActorKind, AuthenticatedActor, RawQueryString},
    models::FrontendRealtimeBootstrap,
    repositories::UpsertCustomerRecord,
    state::ApiState,
};

const WIDGET_CHAT_HTML: &str = include_str!("../../static/widget_chat.html");

#[derive(Debug, Clone, Default)]
struct WidgetQuery {
    shop: Option<String>,
    shop_id: Option<String>,
    customer_id: Option<String>,
    customer_reference: Option<String>,
    conversation_id: Option<String>,
    session_token: Option<String>,
    entry_url: Option<String>,
    embed: bool,
}

#[derive(Debug, Clone, Serialize)]
struct WidgetBootstrap {
    app_origin: String,
    shop_domain: Option<String>,
    shop_id: Option<String>,
    customer_id: Option<String>,
    realtime: FrontendRealtimeBootstrap,
    conversation_id: Option<String>,
    session_token: Option<String>,
    entry_url: Option<String>,
    embed: bool,
    shop_lookup: WidgetLookupState,
}

#[derive(Debug, Clone, Serialize)]
struct WidgetLookupState {
    status: &'static str,
    message: Option<String>,
}

#[get("/widget")]
pub async fn root(state: &State<ApiState>, raw_query: RawQueryString) -> RawHtml<String> {
    render_widget_page(state, parse_widget_query(&raw_query.0)).await
}

#[get("/widget/chat")]
pub async fn chat(state: &State<ApiState>, raw_query: RawQueryString) -> RawHtml<String> {
    render_widget_page(state, parse_widget_query(&raw_query.0)).await
}

#[post("/widget/events", data = "<request>")]
pub async fn collect_storefront_events(
    state: &State<ApiState>,
    request: Json<WidgetStorefrontEventsRequest>,
) -> ApiResult<Json<WidgetStorefrontEventsResponse>> {
    let request = request.into_inner();
    let session_token = normalize_widget_session_token(&request.session_token)
        .ok_or_else(|| ApiError::validation("invalid session_token"))?;
    if request.events.is_empty() {
        return Err(ApiError::validation("events cannot be empty"));
    }
    if request.events.len() > 20 {
        return Err(ApiError::validation("events payload too large"));
    }
    let accepted = request.events.len();

    let normalized_shop = request.shop.as_deref().and_then(normalize_shop_domain);
    let shop_id = if let Some(shop_id) = request.shop_id.as_deref().and_then(normalize_uuid_string)
    {
        shop_id
            .parse::<Uuid>()
            .map_err(|_| ApiError::validation("invalid shop_id"))?
    } else {
        let (resolved, _) = resolve_widget_shop_id(state, normalized_shop.as_deref()).await;
        let resolved = resolved.ok_or_else(|| ApiError::validation("invalid shop"))?;
        resolved
            .parse::<Uuid>()
            .map_err(|_| ApiError::validation("invalid shop resolution"))?
    };

    let repositories = state.repositories.as_ref().ok_or_else(|| {
        ApiError::DependencyUnavailable("repositories not initialized".to_owned())
    })?;
    let shop_id_string = shop_id.to_string();
    let customer_id = resolve_widget_customer_id(
        state,
        Some(&shop_id_string),
        request.customer_id.as_deref(),
        request.customer_reference.as_deref(),
    )
    .await
    .and_then(|value| value.parse::<Uuid>().ok());
    let conversation_id = request
        .conversation_id
        .as_deref()
        .and_then(normalize_uuid_string)
        .and_then(|value| value.parse::<Uuid>().ok());

    for event in request.events {
        let event_type = normalize_storefront_event_type(&event.event_type)
            .ok_or_else(|| ApiError::validation("unsupported storefront event_type"))?;
        let shopify_product_id = event
            .shopify_product_id
            .as_deref()
            .and_then(normalize_shopify_product_reference);
        let product_id = if let Some(shopify_product_id) = shopify_product_id.as_deref() {
            repositories
                .products
                .find_by_shopify_id(shop_id, shopify_product_id)
                .await?
                .map(|product| product.id)
        } else {
            None
        };
        let variant_reference = event
            .shopify_variant_id
            .as_deref()
            .and_then(normalize_shopify_variant_reference);

        repositories
            .storefront_session_events
            .create(&crate::repositories::CreateStorefrontSessionEventRecord {
                shop_id,
                conversation_id,
                customer_id,
                product_id,
                widget_session_token: session_token.clone(),
                event_type: event_type.to_owned(),
                page_url: trim_text(event.page_url),
                referrer_url: trim_text(event.referrer_url),
                search_query: trim_text(event.search_query),
                variant_reference,
                event_payload: json!({
                    "page_type": trim_text(event.page_type),
                    "product_title": trim_text(event.product_title),
                    "product_handle": trim_text(event.product_handle),
                    "shopify_product_id": shopify_product_id,
                    "metadata": if event.metadata.is_object() { event.metadata } else { json!({}) },
                }),
            })
            .await
            .map_err(ApiError::from)?;
    }

    Ok(Json(WidgetStorefrontEventsResponse { accepted }))
}

#[get("/widget/stream?<query..>")]
pub async fn stream(
    state: &State<ApiState>,
    query: WidgetStreamQuery,
    shutdown: Shutdown,
) -> ApiResult<EventStream![]> {
    let services =
        state.services.as_ref().cloned().ok_or_else(|| {
            ApiError::DependencyUnavailable("services not initialized".to_owned())
        })?;
    let shop_id = query
        .shop_id
        .parse::<Uuid>()
        .map_err(|_| ApiError::validation("invalid shop_id"))?;
    let conversation_id = query
        .conversation_id
        .parse::<Uuid>()
        .map_err(|_| ApiError::validation("invalid conversation_id"))?;
    let customer_id = query
        .customer_id
        .as_deref()
        .map(|value| {
            value
                .parse::<Uuid>()
                .map_err(|_| ApiError::validation("invalid customer_id"))
        })
        .transpose()?;
    let actor = AuthenticatedActor {
        shop_id,
        kind: ActorKind::Widget {
            customer_id,
            session_token: Some(query.session_token.clone()),
        },
    };

    let conversation = services
        .conversations
        .get_by_id(&actor, conversation_id)
        .await?;
    let mut last_message_at = conversation.last_message_at;

    Ok(EventStream! {
        yield Event::json(&WidgetStreamEvent {
            event: "ready",
            conversation_id: conversation.id.to_string(),
            last_message_at: Some(last_message_at.to_rfc3339()),
        }).event("ready");

        let mut ticker = interval(Duration::from_secs(1));
        ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);

        loop {
            select! {
                _ = shutdown.clone() => {
                    break;
                }
                _ = ticker.tick() => {
                    match services.conversations.get_by_id(&actor, conversation_id).await {
                        Ok(next) => {
                            if next.last_message_at > last_message_at {
                                last_message_at = next.last_message_at;
                                yield Event::json(&WidgetStreamEvent {
                                    event: "messages",
                                    conversation_id: next.id.to_string(),
                                    last_message_at: Some(last_message_at.to_rfc3339()),
                                }).event("messages");
                            }
                        }
                        Err(error) => {
                            yield Event::json(&WidgetStreamEvent {
                                event: "error",
                                conversation_id: conversation_id.to_string(),
                                last_message_at: Some(last_message_at.to_rfc3339()),
                            }).event("error");
                            let _ = error;
                            break;
                        }
                    }
                }
            }
        }
    })
}

async fn render_widget_page(state: &State<ApiState>, query: WidgetQuery) -> RawHtml<String> {
    let normalized_shop_domain = query.shop.as_deref().and_then(normalize_shop_domain);
    let (resolved_shop_id, shop_lookup) =
        resolve_widget_shop_id(state, normalized_shop_domain.as_deref()).await;
    let effective_shop_id = query.shop_id.clone().or(resolved_shop_id);
    let resolved_customer_id = resolve_widget_customer_id(
        state,
        effective_shop_id.as_deref(),
        query.customer_id.as_deref(),
        query.customer_reference.as_deref(),
    )
    .await;

    let bootstrap = WidgetBootstrap {
        app_origin: state
            .config
            .shopify
            .app_base_url
            .trim_end_matches('/')
            .to_owned(),
        shop_domain: normalized_shop_domain,
        shop_id: effective_shop_id,
        customer_id: resolved_customer_id,
        realtime: FrontendRealtimeBootstrap::from_config(&state.config.supabase),
        conversation_id: query.conversation_id,
        session_token: query.session_token,
        entry_url: query.entry_url,
        embed: query.embed,
        shop_lookup,
    };

    let bootstrap_json = serde_json::to_string(&bootstrap)
        .expect("widget bootstrap should serialize")
        .replace("</", "<\\/");
    let body_class = if bootstrap.embed {
        "widget-page embed-mode"
    } else {
        "widget-page"
    };
    let html = WIDGET_CHAT_HTML
        .replace("__WIDGET_BODY_CLASS__", body_class)
        .replace("__BOOTSTRAP_JSON__", &bootstrap_json);
    RawHtml(html)
}

async fn resolve_widget_shop_id(
    state: &State<ApiState>,
    shop_domain: Option<&str>,
) -> (Option<String>, WidgetLookupState) {
    let Some(shop_domain) = shop_domain else {
        return (
            None,
            WidgetLookupState {
                status: "missing_shop",
                message: Some(
                    "Serve il parametro `shop` o `shop_id` per inizializzare il widget.".to_owned(),
                ),
            },
        );
    };

    let Some(services) = state.services.as_ref() else {
        return (
            None,
            WidgetLookupState {
                status: "services_unavailable",
                message: Some(
                    "I servizi backend non sono inizializzati, quindi il lookup dello shop e' disabilitato."
                        .to_owned(),
                ),
            },
        );
    };

    match services.shops.get_by_domain(shop_domain).await {
        Ok(shop) => (
            Some(shop.id.to_string()),
            WidgetLookupState {
                status: "resolved",
                message: Some(format!(
                    "Shop ID risolto automaticamente per `{shop_domain}`."
                )),
            },
        ),
        Err(ApiError::NotFound(error)) => (
            None,
            WidgetLookupState {
                status: "not_found",
                message: Some(format!(
                    "Non ho trovato uno shop installato per `{shop_domain}`: {error}"
                )),
            },
        ),
        Err(ApiError::DependencyUnavailable(error)) => (
            None,
            WidgetLookupState {
                status: "services_unavailable",
                message: Some(format!(
                    "Non riesco a risolvere lo shop `{shop_domain}` perché una dipendenza backend non è disponibile: {error}"
                )),
            },
        ),
        Err(error) => (
            None,
            WidgetLookupState {
                status: "services_unavailable",
                message: Some(format!(
                    "Errore durante il lookup dello shop `{shop_domain}`: {error}"
                )),
            },
        ),
    }
}

fn parse_widget_query(raw_query: &str) -> WidgetQuery {
    let mut query = WidgetQuery::default();

    for (key, value) in url::form_urlencoded::parse(raw_query.as_bytes()) {
        match key.as_ref() {
            "shop" => query.shop = Some(value.into_owned()),
            "shop_id" => query.shop_id = Some(value.into_owned()),
            "customer_id" => query.customer_id = Some(value.into_owned()),
            "customer_reference" => query.customer_reference = Some(value.into_owned()),
            "conversation_id" => query.conversation_id = Some(value.into_owned()),
            "session_token" => query.session_token = Some(value.into_owned()),
            "entry_url" => query.entry_url = Some(value.into_owned()),
            "embed" => query.embed = matches!(value.as_ref(), "1" | "true" | "yes" | "on"),
            _ => {}
        }
    }

    query
}

fn normalize_shop_domain(shop_domain: &str) -> Option<String> {
    let normalized = shop_domain.trim().to_ascii_lowercase();
    validate_shop_domain(&normalized).then_some(normalized)
}

async fn resolve_widget_customer_id(
    state: &State<ApiState>,
    shop_id: Option<&str>,
    explicit_customer_id: Option<&str>,
    customer_reference: Option<&str>,
) -> Option<String> {
    if let Some(customer_id) = explicit_customer_id.and_then(normalize_uuid_string) {
        return Some(customer_id);
    }

    let customer_reference = customer_reference
        .map(str::trim)
        .filter(|value| !value.is_empty())?;
    let shop_id = shop_id?.parse::<Uuid>().ok()?;
    let repositories = state.repositories.as_ref()?;

    if let Ok(customer_id) = customer_reference.parse::<Uuid>() {
        return repositories
            .customers
            .find_by_id(shop_id, customer_id)
            .await
            .ok()
            .flatten()
            .map(|customer| customer.id.to_string());
    }

    let shopify_customer_id = normalize_shopify_customer_reference(customer_reference)?;
    if let Some(customer) = repositories
        .customers
        .find_by_shopify_id(shop_id, &shopify_customer_id)
        .await
        .ok()
        .flatten()
    {
        return Some(customer.id.to_string());
    }

    repositories
        .customers
        .upsert(&UpsertCustomerRecord {
            shop_id,
            shopify_customer_id,
            email: None,
            first_name: None,
            last_name: None,
            phone: None,
            accepts_marketing: false,
            tags: vec![],
            order_count: 0,
            total_spent_amount: None,
            total_spent_currency_code: None,
            default_address: serde_json::json!({}),
            customer_payload: serde_json::json!({
                "source": "widget_bootstrap",
                "provisional": true,
            }),
            last_seen_at: Some(Utc::now()),
            shopify_updated_at: None,
        })
        .await
        .ok()
        .map(|customer| customer.id.to_string())
}

fn normalize_uuid_string(value: &str) -> Option<String> {
    value
        .trim()
        .parse::<Uuid>()
        .ok()
        .map(|value| value.to_string())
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

#[derive(Debug, Clone, FromForm)]
pub struct WidgetStreamQuery {
    pub shop_id: String,
    pub conversation_id: String,
    pub session_token: String,
    pub customer_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct WidgetStreamEvent {
    event: &'static str,
    conversation_id: String,
    last_message_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WidgetStorefrontEventsRequest {
    pub shop: Option<String>,
    pub shop_id: Option<String>,
    pub customer_id: Option<String>,
    pub customer_reference: Option<String>,
    pub conversation_id: Option<String>,
    pub session_token: String,
    #[serde(default)]
    pub events: Vec<WidgetStorefrontEventInput>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WidgetStorefrontEventInput {
    pub event_type: String,
    pub page_type: Option<String>,
    pub page_url: Option<String>,
    pub referrer_url: Option<String>,
    pub search_query: Option<String>,
    pub product_title: Option<String>,
    pub product_handle: Option<String>,
    pub shopify_product_id: Option<String>,
    pub shopify_variant_id: Option<String>,
    #[serde(default)]
    pub metadata: Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct WidgetStorefrontEventsResponse {
    pub accepted: usize,
}

fn normalize_widget_session_token(value: &str) -> Option<String> {
    let normalized = value.trim();
    if normalized.len() < 12 || normalized.len() > 128 {
        return None;
    }

    normalized
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
        .then_some(normalized.to_owned())
}

fn normalize_storefront_event_type(value: &str) -> Option<&'static str> {
    match value.trim().to_ascii_lowercase().as_str() {
        "page_view" => Some("page_view"),
        "product_view" => Some("product_view"),
        "add_to_cart" => Some("add_to_cart"),
        "search" => Some("search"),
        _ => None,
    }
}

fn normalize_shopify_product_reference(value: &str) -> Option<String> {
    let normalized = value.trim();
    if normalized.is_empty() {
        return None;
    }

    if normalized.starts_with("gid://shopify/Product/") {
        return Some(normalized.to_owned());
    }

    if normalized
        .chars()
        .all(|character| character.is_ascii_digit())
    {
        return Some(format!("gid://shopify/Product/{normalized}"));
    }

    None
}

fn normalize_shopify_variant_reference(value: &str) -> Option<String> {
    let normalized = value.trim();
    if normalized.is_empty() {
        return None;
    }

    if normalized.starts_with("gid://shopify/ProductVariant/") {
        return Some(normalized.to_owned());
    }

    if normalized
        .chars()
        .all(|character| character.is_ascii_digit())
    {
        return Some(format!("gid://shopify/ProductVariant/{normalized}"));
    }

    Some(normalized.to_owned())
}

fn trim_text(value: Option<String>) -> Option<String> {
    value
        .map(|candidate| candidate.trim().to_owned())
        .filter(|candidate| !candidate.is_empty())
}
