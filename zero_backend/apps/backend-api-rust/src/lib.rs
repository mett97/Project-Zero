#[macro_use]
extern crate rocket;

mod bootstrap;
mod clients;
pub mod error;
mod fairings;
mod guards;
pub mod models;
mod realtime;
pub mod repositories;
pub mod routes;
pub mod services;
mod state;

use anyhow::Result;
use rocket::{
    data::{Limits, ToByteUnit},
    shield::{Frame, Shield},
    Build, Rocket,
};
use shared_config::ApiConfig;

use crate::{bootstrap::build_state, state::ApiState};
pub use state::ApiState as BackendApiState;

pub async fn build_rocket(config: ApiConfig) -> Result<Rocket<Build>> {
    let state = build_state(&config).await?;
    Ok(assemble(config, state))
}

pub fn build_test_rocket() -> Rocket<Build> {
    let config = ApiConfig::for_tests();
    let state = ApiState::for_tests(config.clone());
    assemble(config, state)
}

pub fn build_test_rocket_with_ai(
    ai_public_service: std::sync::Arc<dyn services::ai::AiPublicService>,
) -> Rocket<Build> {
    let config = ApiConfig::for_tests();
    let state = ApiState::for_tests_with_ai(config.clone(), ai_public_service);
    assemble(config, state)
}

fn assemble(config: ApiConfig, state: ApiState) -> Rocket<Build> {
    let address = config
        .server
        .host
        .parse()
        .unwrap_or_else(|_| "0.0.0.0".parse().expect("valid fallback address"));
    let request_limits = &config.security.request_limits;

    rocket::custom(rocket::Config {
        address,
        port: config.server.port,
        limits: Limits::new()
            .limit("json", request_limits.json_bytes.bytes())
            .limit("form", request_limits.form_bytes.bytes())
            .limit("string", request_limits.string_bytes.bytes())
            .limit("data-form", request_limits.data_form_bytes.bytes())
            .limit("file", request_limits.file_bytes.bytes()),
        ..rocket::Config::default()
    })
    .manage(state)
    .attach(Shield::default().disable::<Frame>())
    .attach(fairings::RequestIdFairing)
    .attach(fairings::CorsFairing::new(config.security.cors.clone()))
    .mount("/", routes::routes())
}
