use rocket::{http::Status, response::status, serde::json::Json, State};
use shared_domain::{DependencyStatus, LiveHealthResponse, ReadyHealthResponse};

use crate::state::ApiState;

const SERVICE_NAME: &str = "backend-api-rust";

#[get("/health/live")]
pub async fn live(state: &State<ApiState>) -> Json<LiveHealthResponse> {
    Json(LiveHealthResponse::ok(
        SERVICE_NAME,
        state.config.runtime.environment.clone(),
    ))
}

#[get("/health/ready")]
pub async fn ready(state: &State<ApiState>) -> status::Custom<Json<ReadyHealthResponse>> {
    let mut checks = vec![];

    if let Some(database) = &state.database {
        match database.ready().await {
            Ok(()) => checks.push(DependencyStatus::ok("postgres")),
            Err(error) => checks.push(DependencyStatus::failed("postgres", error.to_string())),
        }
    } else {
        checks.push(DependencyStatus::failed("postgres", "not initialized"));
    }

    if let Some(redis) = &state.redis {
        match redis.ready().await {
            Ok(()) => checks.push(DependencyStatus::ok("redis")),
            Err(error) => checks.push(DependencyStatus::failed("redis", error.to_string())),
        }
    } else {
        checks.push(DependencyStatus::failed("redis", "not initialized"));
    }

    let payload = ReadyHealthResponse::from_checks(SERVICE_NAME, checks);
    let status = if payload.is_ready() {
        Status::Ok
    } else {
        Status::ServiceUnavailable
    };

    status::Custom(status, Json(payload))
}
