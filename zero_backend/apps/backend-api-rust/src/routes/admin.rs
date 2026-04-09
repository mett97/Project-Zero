use base64::{
    engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD},
    Engine as _,
};
use chrono::Utc;
use jsonwebtoken::{decode, Algorithm, DecodingKey, Validation};
use rocket::{
    http::{ContentType, Header},
    response::{Responder, Response},
    Request, State,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use shared_domain::{Operator, Shop};
use shared_shopify::{validate_shop_domain, verify_query_hmac};
use std::io::Cursor;

use crate::{
    error::ApiError, guards::RawQueryString, models::FrontendRealtimeBootstrap,
    repositories::UpsertEmbeddedOperatorRecord, state::ApiState,
};
use rocket::serde::json::Json;

const EMBEDDED_CHAT_HTML: &str = include_str!("../../static/admin_chat_dashboard.html");
const EMBEDDED_SYNC_HTML: &str = include_str!("../../static/admin_product_sync.html");

#[derive(Debug, Clone, Copy)]
enum AdminPageTemplate {
    Chat,
    Sync,
}

#[derive(Debug, Clone, Default)]
pub struct EmbeddedAppQuery {
    pub shop: Option<String>,
    pub host: Option<String>,
    pub shop_id: Option<String>,
    pub hmac: Option<String>,
    pub id_token: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct PageBootstrap {
    app_origin: String,
    external_dashboard_url: Option<String>,
    shop_domain: Option<String>,
    host: Option<String>,
    shop_id: Option<String>,
    realtime: FrontendRealtimeBootstrap,
    shop_lookup: ShopLookupState,
    operator_lookup: OperatorLookupState,
    operator: Option<ResolvedOperator>,
}

#[derive(Debug, Clone, Serialize)]
struct ShopLookupState {
    status: &'static str,
    message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct OperatorLookupState {
    status: &'static str,
    message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct ResolvedOperator {
    id: String,
    email: String,
    full_name: Option<String>,
    role_name: String,
}

#[derive(Debug, Clone, Deserialize)]
struct ShopifyIdTokenClaims {
    sub: String,
}

pub struct EmbeddedAdminPage {
    html: String,
    content_security_policy: String,
}

impl<'r> Responder<'r, 'static> for EmbeddedAdminPage {
    fn respond_to(self, _request: &'r Request<'_>) -> rocket::response::Result<'static> {
        Response::build()
            .header(ContentType::HTML)
            .header(Header::new(
                "Content-Security-Policy",
                self.content_security_policy,
            ))
            .sized_body(self.html.len(), Cursor::new(self.html))
            .ok()
    }
}

#[get("/")]
pub async fn root_embedded_app(
    state: &State<ApiState>,
    raw_query: RawQueryString,
) -> EmbeddedAdminPage {
    render_embedded_page(
        state,
        &raw_query.0,
        parse_embedded_query(&raw_query.0),
        AdminPageTemplate::Chat,
    )
    .await
}

#[get("/app")]
pub async fn app_home(state: &State<ApiState>, raw_query: RawQueryString) -> EmbeddedAdminPage {
    render_embedded_page(
        state,
        &raw_query.0,
        parse_embedded_query(&raw_query.0),
        AdminPageTemplate::Chat,
    )
    .await
}

#[get("/app/chat")]
pub async fn app_chat_dashboard(
    state: &State<ApiState>,
    raw_query: RawQueryString,
) -> EmbeddedAdminPage {
    render_embedded_page(
        state,
        &raw_query.0,
        parse_embedded_query(&raw_query.0),
        AdminPageTemplate::Chat,
    )
    .await
}

#[get("/app/product-sync")]
pub async fn app_product_sync(
    state: &State<ApiState>,
    raw_query: RawQueryString,
) -> EmbeddedAdminPage {
    render_embedded_page(
        state,
        &raw_query.0,
        parse_embedded_query(&raw_query.0),
        AdminPageTemplate::Sync,
    )
    .await
}

#[get("/app/customer-sync")]
pub async fn app_customer_sync(
    state: &State<ApiState>,
    raw_query: RawQueryString,
) -> EmbeddedAdminPage {
    render_embedded_page(
        state,
        &raw_query.0,
        parse_embedded_query(&raw_query.0),
        AdminPageTemplate::Sync,
    )
    .await
}

#[get("/admin")]
pub async fn dashboard(state: &State<ApiState>, raw_query: RawQueryString) -> EmbeddedAdminPage {
    render_embedded_page(
        state,
        &raw_query.0,
        parse_embedded_query(&raw_query.0),
        AdminPageTemplate::Chat,
    )
    .await
}

#[get("/admin/chat")]
pub async fn chat_dashboard(
    state: &State<ApiState>,
    raw_query: RawQueryString,
) -> EmbeddedAdminPage {
    render_embedded_page(
        state,
        &raw_query.0,
        parse_embedded_query(&raw_query.0),
        AdminPageTemplate::Chat,
    )
    .await
}

#[get("/admin/product-sync")]
pub async fn product_sync_dashboard(
    state: &State<ApiState>,
    raw_query: RawQueryString,
) -> EmbeddedAdminPage {
    render_embedded_page(
        state,
        &raw_query.0,
        parse_embedded_query(&raw_query.0),
        AdminPageTemplate::Sync,
    )
    .await
}

#[get("/admin/customer-sync")]
pub async fn customer_sync_dashboard(
    state: &State<ApiState>,
    raw_query: RawQueryString,
) -> EmbeddedAdminPage {
    render_embedded_page(
        state,
        &raw_query.0,
        parse_embedded_query(&raw_query.0),
        AdminPageTemplate::Sync,
    )
    .await
}

async fn render_embedded_page(
    state: &State<ApiState>,
    raw_query: &str,
    query: EmbeddedAppQuery,
    template: AdminPageTemplate,
) -> EmbeddedAdminPage {
    let normalized_shop_domain = query.shop.as_deref().and_then(normalize_shop_domain);

    let (resolved_shop_id, shop_lookup, resolved_operator, operator_lookup) =
        resolve_shop_context(state, raw_query, &query, normalized_shop_domain.as_deref()).await;
    let shop_id = query.shop_id.clone().or(resolved_shop_id);

    let bootstrap = PageBootstrap {
        app_origin: state
            .config
            .shopify
            .app_base_url
            .trim_end_matches('/')
            .to_owned(),
        external_dashboard_url: std::env::var("EXTERNAL_DASHBOARD_URL")
            .ok()
            .and_then(|value| normalize_external_dashboard_url(&value)),
        shop_domain: normalized_shop_domain.clone(),
        host: query.host.clone(),
        shop_id,
        realtime: FrontendRealtimeBootstrap::from_config(&state.config.supabase),
        shop_lookup,
        operator_lookup,
        operator: resolved_operator,
    };

    let bootstrap_json = serde_json::to_string(&bootstrap)
        .expect("embedded admin bootstrap should serialize")
        .replace("</", "<\\/");
    let html_template = match template {
        AdminPageTemplate::Chat => EMBEDDED_CHAT_HTML,
        AdminPageTemplate::Sync => EMBEDDED_SYNC_HTML,
    };
    let html = html_template
        .replace(
            "__SHOPIFY_API_KEY__",
            &escape_html(&state.config.shopify.api_key),
        )
        .replace("__BOOTSTRAP_JSON__", &bootstrap_json);

    EmbeddedAdminPage {
        html,
        content_security_policy: embedded_app_csp(),
    }
}

#[derive(Debug, Deserialize)]
pub struct SessionExchangeRequest {
    shop: String,
    host: String,
    id_token: String,
}

#[derive(Debug, Serialize)]
pub struct SessionExchangeResponse {
    session_token: String,
    operator: ResolvedOperator,
}

#[post("/admin/session/exchange", data = "<payload>")]
pub async fn exchange_session(
    state: &State<ApiState>,
    raw_query: RawQueryString,
    payload: Json<SessionExchangeRequest>,
) -> Result<Json<SessionExchangeResponse>, rocket::http::Status> {
    let query = EmbeddedAppQuery {
        shop: Some(payload.shop.clone()),
        host: Some(payload.host.clone()),
        id_token: Some(payload.id_token.clone()),
        ..Default::default()
    };

    let normalized_shop_domain = query.shop.as_deref().and_then(normalize_shop_domain);

    let (shop_id_str, _, resolved_operator_opt, _) = resolve_shop_context(
        state,
        &raw_query.0,
        &query,
        normalized_shop_domain.as_deref(),
    )
    .await;

    let shop_id_str = shop_id_str.ok_or(rocket::http::Status::Unauthorized)?;
    let shop_id = shop_id_str
        .parse::<uuid::Uuid>()
        .map_err(|_| rocket::http::Status::Unauthorized)?;

    let resolved_operator = resolved_operator_opt.ok_or(rocket::http::Status::Unauthorized)?;
    let operator_id = resolved_operator
        .id
        .parse::<uuid::Uuid>()
        .map_err(|_| rocket::http::Status::Unauthorized)?;

    let Some(services) = &state.services else {
        return Err(rocket::http::Status::InternalServerError);
    };

    let session_token = services
        .sessions
        .issue_session_token(operator_id, shop_id)
        .map_err(|_| rocket::http::Status::InternalServerError)?;

    Ok(Json(SessionExchangeResponse {
        session_token,
        operator: resolved_operator,
    }))
}

async fn resolve_shop_context(
    state: &State<ApiState>,
    raw_query: &str,
    query: &EmbeddedAppQuery,
    shop_domain: Option<&str>,
) -> (
    Option<String>,
    ShopLookupState,
    Option<ResolvedOperator>,
    OperatorLookupState,
) {
    let Some(shop_domain) = shop_domain else {
        return (
            None,
            ShopLookupState {
                status: "missing_shop",
                message: Some(
                    "Shopify non ha passato il parametro `shop`, quindi non posso precompilare lo shop ID."
                        .to_owned(),
                ),
            },
            None,
            OperatorLookupState {
                status: "blocked_by_shop",
                message: Some(
                    "Senza il parametro `shop` non posso selezionare automaticamente l'operatore."
                        .to_owned(),
                ),
            },
        );
    };

    let Some(services) = state.services.as_ref() else {
        return (
            None,
            ShopLookupState {
                status: "services_unavailable",
                message: Some(
                    "I servizi backend non sono inizializzati, quindi il lookup dello shop è disabilitato."
                        .to_owned(),
                ),
            },
            None,
            OperatorLookupState {
                status: "services_unavailable",
                message: Some(
                    "I servizi backend non sono inizializzati, quindi il resolver operatori è disabilitato."
                        .to_owned(),
                ),
            },
        );
    };

    match services.shops.get_by_domain(shop_domain).await {
        Ok(shop) => {
            let (resolved_operator, operator_lookup) =
                resolve_default_operator(state, raw_query, query, &shop).await;
            (
                Some(shop.id.to_string()),
                ShopLookupState {
                    status: "resolved",
                    message: Some(format!(
                        "Shop ID risolto automaticamente per `{shop_domain}`."
                    )),
                },
                resolved_operator,
                operator_lookup,
            )
        }
        Err(ApiError::NotFound(error)) => (
            None,
            ShopLookupState {
                status: "not_found",
                message: Some(format!(
                    "Non ho trovato uno shop installato per `{shop_domain}`: {error}"
                )),
            },
            None,
            OperatorLookupState {
                status: "blocked_by_shop",
                message: Some(
                    "Finché lo shop non viene risolto non posso selezionare automaticamente l'operatore."
                        .to_owned(),
                ),
            },
        ),
        Err(ApiError::DependencyUnavailable(error)) => (
            None,
            ShopLookupState {
                status: "services_unavailable",
                message: Some(format!(
                    "Non riesco a risolvere lo shop `{shop_domain}` perché una dipendenza backend non è disponibile: {error}"
                )),
            },
            None,
            OperatorLookupState {
                status: "services_unavailable",
                message: Some(
                    "Il resolver operatori è bloccato finché il backend non recupera il contesto shop."
                        .to_owned(),
                ),
            },
        ),
        Err(error) => (
            None,
            ShopLookupState {
                status: "services_unavailable",
                message: Some(format!(
                    "Errore durante il lookup dello shop `{shop_domain}`: {error}"
                )),
            },
            None,
            OperatorLookupState {
                status: "services_unavailable",
                message: Some(
                    "Il resolver operatori è bloccato finché il backend non recupera il contesto shop."
                        .to_owned(),
                ),
            },
        ),
    }
}

async fn resolve_default_operator(
    state: &State<ApiState>,
    raw_query: &str,
    query: &EmbeddedAppQuery,
    shop: &Shop,
) -> (Option<ResolvedOperator>, OperatorLookupState) {
    let Some(repositories) = state.repositories.as_ref() else {
        return (
            None,
            OperatorLookupState {
                status: "repositories_unavailable",
                message: Some(
                    "I repository backend non sono inizializzati, quindi la risoluzione dell'operatore è disabilitata."
                        .to_owned(),
                ),
            },
        );
    };

    match repositories
        .operators
        .find_default_by_shop(shop.id, shop.shop_email.as_deref())
        .await
    {
        Ok(Some(operator)) => (
            Some(ResolvedOperator::from(operator)),
            OperatorLookupState {
                status: "resolved",
                message: Some(
                    "Operatore selezionato automaticamente dal database per questo shop."
                        .to_owned(),
                ),
            },
        ),
        Ok(None) => match build_embedded_operator_record(
            &state.config.shopify.api_secret,
            &state.config.shopify.api_key,
            raw_query,
            query,
            shop,
        ) {
            Some(record) => match repositories.operators.upsert_embedded_operator(&record).await {
                Ok(operator) => (
                    Some(ResolvedOperator::from(operator)),
                    OperatorLookupState {
                        status: "resolved",
                        message: Some(
                            "Operatore creato automaticamente al primo accesso Shopify Admin."
                                .to_owned(),
                        ),
                    },
                ),
                Err(error) => (
                    None,
                    OperatorLookupState {
                        status: "lookup_failed",
                        message: Some(format!(
                            "Errore durante il provisioning automatico dell'operatore: {error}"
                        )),
                    },
                ),
            },
            None => (
                None,
                OperatorLookupState {
                    status: "not_found",
                    message: Some(
                        "Non esistono operatori attivi per questo shop e la richiesta embedded non contiene un contesto Shopify verificabile per crearne uno automaticamente.".to_owned(),
                    ),
                },
            ),
        },
        Err(error) => (
            None,
            OperatorLookupState {
                status: "lookup_failed",
                message: Some(format!(
                    "Errore durante la risoluzione automatica dell'operatore: {error}"
                )),
            },
        ),
    }
}

fn normalize_shop_domain(shop_domain: &str) -> Option<String> {
    let normalized = shop_domain.trim().to_ascii_lowercase();
    validate_shop_domain(&normalized).then_some(normalized)
}

fn normalize_external_dashboard_url(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }

    let url = url::Url::parse(trimmed).ok()?;
    matches!(url.scheme(), "http" | "https").then_some(trimmed.trim_end_matches('/').to_owned())
}

fn parse_embedded_query(raw_query: &str) -> EmbeddedAppQuery {
    let mut query = EmbeddedAppQuery::default();

    for (key, value) in url::form_urlencoded::parse(raw_query.as_bytes()) {
        match key.as_ref() {
            "shop" => query.shop = Some(value.into_owned()),
            "host" => query.host = Some(value.into_owned()),
            "shop_id" => query.shop_id = Some(value.into_owned()),
            "hmac" => query.hmac = Some(value.into_owned()),
            "id_token" => query.id_token = Some(value.into_owned()),
            _ => {}
        }
    }

    query
}

fn build_embedded_operator_record(
    api_secret: &str,
    api_key: &str,
    raw_query: &str,
    query: &EmbeddedAppQuery,
    shop: &Shop,
) -> Option<UpsertEmbeddedOperatorRecord> {
    let embedded_request_verified = is_verified_embedded_request(api_secret, raw_query, query);
    let verified_subject = query.id_token.as_deref().and_then(|token| {
        verify_shopify_admin_subject(api_secret, api_key, &shop.shop_domain, token)
    });

    if verified_subject.is_none() && !embedded_request_verified {
        return None;
    }

    let fallback_subject = embedded_request_verified
        .then(|| {
            query
                .id_token
                .as_deref()
                .and_then(decode_shopify_admin_subject)
        })
        .flatten();

    let email = verified_subject
        .or(fallback_subject)
        .map(|subject| {
            format!(
                "shopify-admin+{}@{}",
                sanitize_email_local_part(&subject),
                shop.shop_domain
            )
        })
        .or_else(|| {
            embedded_request_verified
                .then(|| shop.shop_email.clone())
                .flatten()
        })
        .unwrap_or_else(|| format!("shopify-admin@{}", shop.shop_domain));

    Some(UpsertEmbeddedOperatorRecord {
        shop_id: shop.id,
        email,
        full_name: shop
            .shop_owner_name
            .clone()
            .or_else(|| Some("Shopify Admin".to_owned())),
        role_name: "admin".to_owned(),
        last_seen_at: Some(Utc::now()),
    })
}

fn verify_shopify_admin_subject(
    api_secret: &str,
    api_key: &str,
    expected_shop_domain: &str,
    id_token: &str,
) -> Option<String> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.validate_aud = false;
    validation.validate_nbf = true;
    validation.set_required_spec_claims(&["exp"]);

    let claims = decode::<Value>(
        id_token,
        &DecodingKey::from_secret(api_secret.as_bytes()),
        &validation,
    )
    .ok()?
    .claims;

    let sub = claims.get("sub")?.as_str()?.trim();
    let aud = extract_string_claim(&claims, "aud")?;
    let dest = extract_string_claim(&claims, "dest").and_then(normalize_shop_domain_claim)?;

    if aud != api_key || dest != expected_shop_domain {
        return None;
    }

    if let Some(issuer) = extract_string_claim(&claims, "iss") {
        let issuer_shop = normalize_shop_domain_claim(issuer)?;
        if issuer_shop != dest {
            return None;
        }
    }

    (!sub.is_empty()).then(|| sub.to_owned())
}

fn extract_string_claim<'a>(claims: &'a Value, claim: &str) -> Option<&'a str> {
    match claims.get(claim)? {
        Value::String(value) => Some(value.as_str()),
        Value::Array(values) => values.iter().find_map(Value::as_str),
        _ => None,
    }
}

fn normalize_shop_domain_claim(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Ok(url) = url::Url::parse(trimmed) {
        return url.host_str().and_then(normalize_shop_domain);
    }

    normalize_shop_domain(trimmed)
}

fn decode_shopify_admin_subject(id_token: &str) -> Option<String> {
    let payload = id_token.split('.').nth(1)?;
    let decoded = URL_SAFE_NO_PAD
        .decode(payload)
        .or_else(|_| URL_SAFE.decode(payload))
        .ok()?;
    let claims = serde_json::from_slice::<ShopifyIdTokenClaims>(&decoded).ok()?;
    let normalized = claims.sub.trim();

    (!normalized.is_empty()).then(|| normalized.to_owned())
}

fn sanitize_email_local_part(value: &str) -> String {
    let sanitized = value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '+' | '-') {
                character
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .to_owned();

    if sanitized.is_empty() {
        "embedded-admin".to_owned()
    } else {
        sanitized
    }
}

fn is_verified_embedded_request(
    api_secret: &str,
    raw_query: &str,
    query: &EmbeddedAppQuery,
) -> bool {
    query
        .hmac
        .as_deref()
        .and_then(|provided_hmac| verify_query_hmac(api_secret, raw_query, provided_hmac).ok())
        .unwrap_or(false)
}

fn embedded_app_csp() -> String {
    "frame-ancestors *;".to_owned()
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

impl From<Operator> for ResolvedOperator {
    fn from(value: Operator) -> Self {
        Self {
            id: value.id.to_string(),
            email: value.email,
            full_name: value.full_name,
            role_name: value.role_name,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{build_embedded_operator_record, decode_shopify_admin_subject, EmbeddedAppQuery};
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    use chrono::Utc;
    use hmac::{Hmac, Mac};
    use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
    use serde_json::json;
    use sha2::Sha256;
    use shared_domain::{Shop, ShopStatus};
    use uuid::Uuid;

    #[test]
    fn decodes_shopify_subject_from_id_token() {
        let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"HS256","typ":"JWT"}"#);
        let payload = URL_SAFE_NO_PAD.encode(r#"{"sub":"100109877447"}"#);
        let token = format!("{header}.{payload}.signature");

        assert_eq!(
            decode_shopify_admin_subject(&token).as_deref(),
            Some("100109877447")
        );
    }

    #[test]
    fn builds_embedded_operator_seed_from_verified_shopify_query() {
        let id_token = {
            let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"HS256","typ":"JWT"}"#);
            let payload = URL_SAFE_NO_PAD.encode(r#"{"sub":"100109877447"}"#);
            format!("{header}.{payload}.signature")
        };
        let unsigned_query = format!(
            "embedded=1&host=admin.shopify.com%2Fstore%2Fdemo-shop&id_token={id_token}&shop=demo-shop.myshopify.com"
        );

        let mut mac = Hmac::<Sha256>::new_from_slice(b"test-secret").expect("hmac");
        mac.update(unsigned_query.as_bytes());
        let hmac = hex::encode(mac.finalize().into_bytes());
        let raw_query = format!("{unsigned_query}&hmac={hmac}");
        let query = EmbeddedAppQuery {
            shop: Some("demo-shop.myshopify.com".to_owned()),
            host: Some("admin.shopify.com/store/demo-shop".to_owned()),
            shop_id: None,
            hmac: Some(hmac),
            id_token: Some(id_token),
        };
        let now = Utc::now();
        let shop = Shop {
            id: Uuid::new_v4(),
            shop_domain: "demo-shop.myshopify.com".to_owned(),
            shopify_shop_id: None,
            status: ShopStatus::Active,
            shop_name: None,
            shop_email: None,
            shop_owner_name: Some("Demo Owner".to_owned()),
            timezone: None,
            currency_code: None,
            locale: None,
            shopify_plan_name: None,
            access_token_encrypted: None,
            scopes: vec![],
            installation_payload: serde_json::json!({}),
            settings: serde_json::json!({}),
            installed_at: now,
            uninstalled_at: None,
            last_catalog_sync_at: None,
            last_customer_sync_at: None,
            created_at: now,
            updated_at: now,
        };

        let record =
            build_embedded_operator_record("test-secret", "shopify-key", &raw_query, &query, &shop)
                .expect("operator record");

        assert_eq!(
            record.email,
            "shopify-admin+100109877447@demo-shop.myshopify.com"
        );
        assert_eq!(record.full_name.as_deref(), Some("Demo Owner"));
        assert_eq!(record.role_name, "admin");
        assert_eq!(record.shop_id, shop.id);
        assert!(record.last_seen_at.is_some());
    }

    #[test]
    fn builds_embedded_operator_seed_from_verified_id_token_without_hmac() {
        let now = Utc::now().timestamp();
        let id_token = encode(
            &Header::new(Algorithm::HS256),
            &json!({
                "iss": "https://demo-shop.myshopify.com/admin",
                "dest": "https://demo-shop.myshopify.com",
                "aud": "shopify-key",
                "sub": "100109877447",
                "exp": now + 300,
                "nbf": now - 5,
                "iat": now - 5,
                "jti": Uuid::new_v4().to_string(),
            }),
            &EncodingKey::from_secret(b"test-secret"),
        )
        .expect("jwt");

        let query = EmbeddedAppQuery {
            shop: Some("demo-shop.myshopify.com".to_owned()),
            host: Some("admin.shopify.com/store/demo-shop".to_owned()),
            shop_id: None,
            hmac: None,
            id_token: Some(id_token),
        };
        let now = Utc::now();
        let shop = Shop {
            id: Uuid::new_v4(),
            shop_domain: "demo-shop.myshopify.com".to_owned(),
            shopify_shop_id: None,
            status: ShopStatus::Active,
            shop_name: None,
            shop_email: None,
            shop_owner_name: Some("Demo Owner".to_owned()),
            timezone: None,
            currency_code: None,
            locale: None,
            shopify_plan_name: None,
            access_token_encrypted: None,
            scopes: vec![],
            installation_payload: serde_json::json!({}),
            settings: serde_json::json!({}),
            installed_at: now,
            uninstalled_at: None,
            last_catalog_sync_at: None,
            last_customer_sync_at: None,
            created_at: now,
            updated_at: now,
        };

        let record =
            build_embedded_operator_record("test-secret", "shopify-key", "", &query, &shop)
                .expect("operator record");

        assert_eq!(
            record.email,
            "shopify-admin+100109877447@demo-shop.myshopify.com"
        );
        assert_eq!(record.full_name.as_deref(), Some("Demo Owner"));
        assert_eq!(record.role_name, "admin");
        assert_eq!(record.shop_id, shop.id);
        assert!(record.last_seen_at.is_some());
    }
}
