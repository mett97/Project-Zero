use rocket::{serde::json::Json, State};
use uuid::Uuid;

use crate::{
    error::{ApiError, ApiResult},
    guards::AuthenticatedActor,
    models::{RealtimeSessionQuery, RealtimeSessionResponse},
    services::realtime_auth,
    state::ApiState,
};

#[get("/realtime/session?<query..>")]
pub async fn session(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    query: RealtimeSessionQuery,
) -> ApiResult<Json<RealtimeSessionResponse>> {
    let conversation_id = query
        .conversation_id
        .as_deref()
        .map(parse_uuid_param)
        .transpose()?;

    if actor.is_widget() || conversation_id.is_some() {
        let services = state.services.as_ref().ok_or_else(|| {
            ApiError::DependencyUnavailable("services not initialized".to_owned())
        })?;
        let conversation_id = conversation_id.ok_or_else(|| {
            ApiError::validation("conversation_id is required for widget realtime sessions")
        })?;
        services
            .conversations
            .get_by_id(&actor, conversation_id)
            .await?;
    }

    let session = realtime_auth::issue_realtime_session(&state.config, &actor, conversation_id)?;

    Ok(Json(RealtimeSessionResponse {
        access_token: session.access_token,
        expires_at: session.expires_at,
        actor_type: session.actor_type.to_owned(),
        shop_id: session.shop_id,
        conversation_id: session.conversation_id,
    }))
}

fn parse_uuid_param(value: &str) -> ApiResult<Uuid> {
    value
        .parse::<Uuid>()
        .map_err(|_| ApiError::validation("invalid conversation_id"))
}
