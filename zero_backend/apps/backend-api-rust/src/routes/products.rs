use crate::{
    error::{ApiError, ApiResult},
    guards::AuthenticatedActor,
    models::{
        ProductResponse, ProductSearchRequest, ProductSearchResponse, ProductSyncEnqueuedResponse,
    },
    services::security::{enforce_ai_bucket, enforce_sync_bucket},
    state::ApiState,
};
use rocket::{serde::json::Json, State};
use uuid::Uuid;

#[get("/products?<query..>")]
pub async fn list(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    query: ProductSearchRequest,
) -> ApiResult<Json<ProductSearchResponse>> {
    perform_search(state, actor, query).await
}

#[get("/products/search?<query..>")]
pub async fn search(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    query: ProductSearchRequest,
) -> ApiResult<Json<ProductSearchResponse>> {
    perform_search(state, actor, query).await
}

#[post("/products/search", data = "<request>")]
pub async fn search_body(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    request: Json<ProductSearchRequest>,
) -> ApiResult<Json<ProductSearchResponse>> {
    perform_search(state, actor, request.into_inner()).await
}

async fn perform_search(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    request: ProductSearchRequest,
) -> ApiResult<Json<ProductSearchResponse>> {
    enforce_ai_bucket(state.inner(), &actor).await?;
    let services = services(state)?;
    let page = services
        .products
        .search(&actor, request.into_filters(actor.shop_id)?)
        .await?;

    Ok(Json(ProductSearchResponse::from(page)))
}

#[get("/products/<product_id>")]
pub async fn get(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    product_id: String,
) -> ApiResult<Json<ProductResponse>> {
    let services = services(state)?;
    let product_id = parse_uuid_param(&product_id, "product_id")?;
    let product = services.products.get_by_id(&actor, product_id).await?;

    Ok(Json(product.into()))
}

#[post("/products/sync/full")]
pub async fn sync_full(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
) -> ApiResult<Json<ProductSyncEnqueuedResponse>> {
    enforce_sync_bucket(state.inner(), &actor).await?;
    let services = services(state)?;
    let job = services.products.enqueue_full_sync(&actor).await?;

    Ok(Json(job.into()))
}

#[post("/products/sync/<product_reference>")]
pub async fn sync_single(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    product_reference: String,
) -> ApiResult<Json<ProductSyncEnqueuedResponse>> {
    enforce_sync_bucket(state.inner(), &actor).await?;
    let services = services(state)?;
    let job = services
        .products
        .enqueue_single_sync(&actor, product_reference)
        .await?;

    Ok(Json(job.into()))
}

#[post("/products/reindex/<product_id>")]
pub async fn reindex(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    product_id: String,
) -> ApiResult<Json<ProductSyncEnqueuedResponse>> {
    enforce_sync_bucket(state.inner(), &actor).await?;
    let services = services(state)?;
    let product_id = parse_uuid_param(&product_id, "product_id")?;
    let job = services
        .products
        .enqueue_reindex(&actor, product_id)
        .await?;

    Ok(Json(job.into()))
}

fn services(state: &State<ApiState>) -> ApiResult<&crate::services::ServiceContainer> {
    state
        .services
        .as_ref()
        .ok_or_else(|| ApiError::DependencyUnavailable("services not initialized".to_owned()))
}

fn parse_uuid_param(value: &str, field: &str) -> ApiResult<Uuid> {
    value
        .parse::<Uuid>()
        .map_err(|_| ApiError::validation(format!("invalid {field}")))
}
