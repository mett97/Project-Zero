use crate::{
    error::{ApiError, ApiResult},
    guards::AuthenticatedActor,
    models::{
        AttachmentUploadForm, ConversationResponse, CreateTextMessageRequest,
        MarkConversationReadRequest, MessageListQuery, MessageResponse, ProductPushRequest,
        TypingRequest, TypingResponse,
    },
    services::{
        attachments::read_temp_file_bytes, security::enforce_chat_write_bucket,
        AttachmentUploadInput,
    },
    state::ApiState,
};
use rocket::{form::Form, serde::json::Json, State};
use uuid::Uuid;

#[get("/conversations/<conversation_id>/messages?<query..>")]
pub async fn list(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    conversation_id: String,
    query: MessageListQuery,
) -> ApiResult<Json<Vec<MessageResponse>>> {
    let services = services(state)?;
    let conversation_id = parse_uuid_param(&conversation_id, "conversation_id")?;
    let messages = services
        .messages
        .list_by_conversation(&actor, query.into_params(actor.shop_id, conversation_id)?)
        .await?;

    Ok(Json(messages.into_iter().map(Into::into).collect()))
}

#[post("/conversations/<conversation_id>/messages", data = "<request>")]
pub async fn create(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    conversation_id: String,
    request: Json<CreateTextMessageRequest>,
) -> ApiResult<Json<MessageResponse>> {
    create_text_message(state, actor, conversation_id, request).await
}

#[post("/conversations/<conversation_id>/messages/text", data = "<request>")]
pub async fn create_text(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    conversation_id: String,
    request: Json<CreateTextMessageRequest>,
) -> ApiResult<Json<MessageResponse>> {
    create_text_message(state, actor, conversation_id, request).await
}

async fn create_text_message(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    conversation_id: String,
    request: Json<CreateTextMessageRequest>,
) -> ApiResult<Json<MessageResponse>> {
    let conversation_id = parse_uuid_param(&conversation_id, "conversation_id")?;
    enforce_chat_write_bucket(state.inner(), &actor, conversation_id).await?;
    let services = services(state)?;
    let message = services
        .messages
        .create_text_message(&actor, request.into_inner().into_command(conversation_id))
        .await?;

    Ok(Json(message.into()))
}

#[post("/conversations/<conversation_id>/read", data = "<request>")]
pub async fn mark_read(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    conversation_id: String,
    request: Json<MarkConversationReadRequest>,
) -> ApiResult<Json<ConversationResponse>> {
    let conversation_id = parse_uuid_param(&conversation_id, "conversation_id")?;
    enforce_chat_write_bucket(state.inner(), &actor, conversation_id).await?;
    let services = services(state)?;
    let conversation = services
        .conversations
        .mark_read(&actor, conversation_id, request.last_read_message_id)
        .await?;

    Ok(Json(ConversationResponse::from_domain(conversation)))
}

#[post("/conversations/<conversation_id>/typing", data = "<request>")]
pub async fn typing(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    conversation_id: String,
    request: Json<TypingRequest>,
) -> ApiResult<Json<TypingResponse>> {
    let conversation_id = parse_uuid_param(&conversation_id, "conversation_id")?;
    enforce_chat_write_bucket(state.inner(), &actor, conversation_id).await?;
    let services = services(state)?;
    let accepted = services
        .conversations
        .record_typing(&actor, conversation_id, request.is_typing)
        .await?;

    Ok(Json(accepted.into()))
}

#[post(
    "/conversations/<conversation_id>/messages/product-push",
    data = "<request>"
)]
pub async fn product_push(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    conversation_id: String,
    request: Json<ProductPushRequest>,
) -> ApiResult<Json<MessageResponse>> {
    let conversation_id = parse_uuid_param(&conversation_id, "conversation_id")?;
    enforce_chat_write_bucket(state.inner(), &actor, conversation_id).await?;
    let services = services(state)?;
    let message = services
        .messages
        .create_product_push(&actor, request.into_inner().into_command(conversation_id))
        .await?;

    Ok(Json(message.into()))
}

#[post(
    "/conversations/<conversation_id>/messages/attachment",
    data = "<form>"
)]
pub async fn attachment(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    conversation_id: String,
    form: Form<AttachmentUploadForm<'_>>,
) -> ApiResult<Json<MessageResponse>> {
    let conversation_id = parse_uuid_param(&conversation_id, "conversation_id")?;
    enforce_chat_write_bucket(state.inner(), &actor, conversation_id).await?;
    let services = services(state)?;
    let mime_type = form
        .mime_type
        .clone()
        .or_else(|| form.file.content_type().map(ToString::to_string))
        .ok_or_else(|| ApiError::validation("attachment mime type is required"))?;
    let file_name = form
        .file_name
        .clone()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "upload.bin".to_owned());
    let client_message_id = form
        .client_message_id
        .as_deref()
        .map(parse_uuid_param_client_message_id)
        .transpose()?;
    let bytes = read_temp_file_bytes(&form.file)?;

    let uploaded = services
        .attachments
        .upload_attachment(
            &actor,
            AttachmentUploadInput {
                conversation_id,
                file_name,
                mime_type,
                bytes,
                body_text: form.body_text.clone(),
                client_message_id,
            },
        )
        .await?;

    Ok(Json(uploaded.into()))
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

fn parse_uuid_param_client_message_id(value: &str) -> ApiResult<Uuid> {
    value
        .parse::<Uuid>()
        .map_err(|_| ApiError::validation("invalid client_message_id"))
}
