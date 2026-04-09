use crate::{
    error::{ApiError, ApiResult},
    guards::AuthenticatedActor,
    models::{
        AssignConversationRequest, ConversationListQuery, ConversationResponse,
        CreateConversationRequest, CreateConversationResponse, SetConversationStatusRequest,
        UpdateConversationRequest,
    },
    services::{
        security::enforce_chat_write_bucket, CreateConversationCommand, UpdateConversationCommand,
    },
    state::ApiState,
};
use rocket::{serde::json::Json, State};
use serde_json::Value;
use uuid::Uuid;

#[post("/conversations", data = "<request>")]
pub async fn create(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    request: Json<CreateConversationRequest>,
) -> ApiResult<Json<CreateConversationResponse>> {
    enforce_chat_write_bucket(state.inner(), &actor, Uuid::nil()).await?;
    let services = services(state)?;
    let command = CreateConversationCommand {
        customer_id: request.customer_id,
        assigned_operator_id: request.assigned_operator_id,
        subject: request.subject.clone(),
        channel: request.channel.clone(),
        priority: request.priority.unwrap_or(0),
        conversation_payload: request
            .conversation_payload
            .clone()
            .unwrap_or_else(empty_object),
    };

    let created = services
        .conversations
        .create_conversation(&actor, command)
        .await?;

    Ok(Json(created.into()))
}

#[get("/conversations?<query..>")]
pub async fn list(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    query: ConversationListQuery,
) -> ApiResult<Json<Vec<ConversationResponse>>> {
    let services = services(state)?;
    let conversations = services
        .conversations
        .list_by_shop(&actor, query.into_params(actor.shop_id)?)
        .await?;

    Ok(Json(
        conversations
            .into_iter()
            .map(ConversationResponse::from_domain)
            .collect(),
    ))
}

#[get("/conversations/<conversation_id>")]
pub async fn get(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    conversation_id: String,
) -> ApiResult<Json<ConversationResponse>> {
    let services = services(state)?;
    let conversation_id = parse_uuid_param(&conversation_id, "conversation_id")?;
    let conversation = services
        .conversations
        .get_by_id(&actor, conversation_id)
        .await?;

    Ok(Json(ConversationResponse::from_domain(conversation)))
}

#[patch("/conversations/<conversation_id>", data = "<request>")]
pub async fn patch(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    conversation_id: String,
    request: Json<UpdateConversationRequest>,
) -> ApiResult<Json<ConversationResponse>> {
    let conversation_id = parse_uuid_param(&conversation_id, "conversation_id")?;
    enforce_chat_write_bucket(state.inner(), &actor, conversation_id).await?;
    let services = services(state)?;
    let updated = services
        .conversations
        .update_conversation(
            &actor,
            conversation_id,
            UpdateConversationCommand {
                subject: request.subject.clone(),
                priority: request.priority,
                payload_patch: request
                    .conversation_payload_patch
                    .clone()
                    .unwrap_or_else(empty_object),
            },
        )
        .await?;

    Ok(Json(ConversationResponse::from_domain(updated)))
}

#[post("/conversations/<conversation_id>/assign", data = "<request>")]
pub async fn assign(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    conversation_id: String,
    request: Json<AssignConversationRequest>,
) -> ApiResult<Json<ConversationResponse>> {
    let conversation_id = parse_uuid_param(&conversation_id, "conversation_id")?;
    enforce_chat_write_bucket(state.inner(), &actor, conversation_id).await?;
    let services = services(state)?;
    let updated = services
        .conversations
        .assign(&actor, conversation_id, request.operator_id)
        .await?;

    Ok(Json(ConversationResponse::from_domain(updated)))
}

#[post("/conversations/<conversation_id>/status", data = "<request>")]
pub async fn set_status(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    conversation_id: String,
    request: Json<SetConversationStatusRequest>,
) -> ApiResult<Json<ConversationResponse>> {
    let conversation_id = parse_uuid_param(&conversation_id, "conversation_id")?;
    enforce_chat_write_bucket(state.inner(), &actor, conversation_id).await?;
    let should_close = request.into_inner().should_close()?;
    let services = services(state)?;
    let updated = if should_close {
        services
            .conversations
            .close(&actor, conversation_id)
            .await?
    } else {
        services
            .conversations
            .reopen(&actor, conversation_id)
            .await?
    };

    Ok(Json(ConversationResponse::from_domain(updated)))
}

#[post("/conversations/<conversation_id>/close")]
pub async fn close(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    conversation_id: String,
) -> ApiResult<Json<ConversationResponse>> {
    let conversation_id = parse_uuid_param(&conversation_id, "conversation_id")?;
    enforce_chat_write_bucket(state.inner(), &actor, conversation_id).await?;
    let services = services(state)?;
    let updated = services
        .conversations
        .close(&actor, conversation_id)
        .await?;
    Ok(Json(ConversationResponse::from_domain(updated)))
}

#[post("/conversations/<conversation_id>/reopen")]
pub async fn reopen(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    conversation_id: String,
) -> ApiResult<Json<ConversationResponse>> {
    let conversation_id = parse_uuid_param(&conversation_id, "conversation_id")?;
    enforce_chat_write_bucket(state.inner(), &actor, conversation_id).await?;
    let services = services(state)?;
    let updated = services
        .conversations
        .reopen(&actor, conversation_id)
        .await?;
    Ok(Json(ConversationResponse::from_domain(updated)))
}

fn services(state: &State<ApiState>) -> ApiResult<&crate::services::ServiceContainer> {
    state
        .services
        .as_ref()
        .ok_or_else(|| ApiError::DependencyUnavailable("services not initialized".to_owned()))
}

fn empty_object() -> Value {
    Value::Object(Default::default())
}

fn parse_uuid_param(value: &str, field: &str) -> ApiResult<Uuid> {
    value
        .parse::<Uuid>()
        .map_err(|_| ApiError::validation(format!("invalid {field}")))
}
