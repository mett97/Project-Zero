use crate::{
    error::{ApiError, ApiResult},
    guards::AuthenticatedActor,
    models::{
        CustomerListQuery, CustomerLookupRequest, CustomerResponse, CustomerSyncEnqueuedResponse,
        CustomerSyncRequest,
    },
    services::security::enforce_sync_bucket,
    state::ApiState,
};
use rocket::{serde::json::Json, State};
use uuid::Uuid;

#[get("/customers?<query..>")]
pub async fn list(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    query: CustomerListQuery,
) -> ApiResult<Json<Vec<CustomerResponse>>> {
    perform_list(state, actor, query).await
}

#[post("/customers/search", data = "<request>")]
pub async fn search(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    request: Json<CustomerListQuery>,
) -> ApiResult<Json<Vec<CustomerResponse>>> {
    perform_list(state, actor, request.into_inner()).await
}

async fn perform_list(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    query: CustomerListQuery,
) -> ApiResult<Json<Vec<CustomerResponse>>> {
    let services = services(state)?;
    let customers = services
        .customers
        .list_by_shop(&actor, query.into_params(actor.shop_id)?)
        .await?;

    Ok(Json(customers.into_iter().map(Into::into).collect()))
}

#[get("/customers/<customer_id>")]
pub async fn get(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    customer_id: String,
) -> ApiResult<Json<CustomerResponse>> {
    let services = services(state)?;
    let customer_id = parse_uuid_param(&customer_id, "customer_id")?;
    let customer = services.customers.get_by_id(&actor, customer_id).await?;

    Ok(Json(customer.into()))
}

#[post("/customers/lookup", data = "<request>")]
pub async fn lookup(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    request: Json<CustomerLookupRequest>,
) -> ApiResult<Json<CustomerResponse>> {
    let lookup = request.into_inner().into_lookup()?;
    let services = services(state)?;
    let customer = match lookup {
        crate::models::customer::CustomerLookupKey::CustomerId(customer_id) => {
            services.customers.get_by_id(&actor, customer_id).await?
        }
        crate::models::customer::CustomerLookupKey::ShopifyCustomerId(shopify_customer_id) => {
            services
                .customers
                .get_by_shopify_id(&actor, &shopify_customer_id)
                .await?
        }
    };

    Ok(Json(customer.into()))
}

#[post("/customers/sync/full")]
pub async fn sync_full(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
) -> ApiResult<Json<CustomerSyncEnqueuedResponse>> {
    enforce_sync_bucket(state.inner(), &actor).await?;
    let services = services(state)?;
    let job = services.customers.enqueue_full_sync(&actor).await?;

    Ok(Json(job.into()))
}

#[post("/customers/sync/<customer_reference>")]
pub async fn sync_single(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    customer_reference: String,
) -> ApiResult<Json<CustomerSyncEnqueuedResponse>> {
    enforce_sync_bucket(state.inner(), &actor).await?;
    let services = services(state)?;
    let job = services
        .customers
        .enqueue_single_sync(&actor, customer_reference)
        .await?;

    Ok(Json(job.into()))
}

#[post("/customers/sync", data = "<request>")]
pub async fn sync(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    request: Json<CustomerSyncRequest>,
) -> ApiResult<Json<CustomerSyncEnqueuedResponse>> {
    enforce_sync_bucket(state.inner(), &actor).await?;
    let services = services(state)?;
    let request = request.into_inner();
    let job = match request.normalized_reference() {
        Some(customer_reference) => {
            services
                .customers
                .enqueue_single_sync(&actor, customer_reference)
                .await?
        }
        None => services.customers.enqueue_full_sync(&actor).await?,
    };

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
