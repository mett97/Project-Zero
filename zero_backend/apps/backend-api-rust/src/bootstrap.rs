use anyhow::Result;
use shared_ai_clients::AiServiceClients;
use shared_config::ApiConfig;
use shared_db::DatabasePool;
use shared_redis::RedisStore;
use std::sync::Arc;

use crate::{
    repositories::RepositoryContainer,
    services::{LiveAiPublicService, ServiceContainer},
    state::ApiState,
};

pub async fn build_state(config: &ApiConfig) -> Result<ApiState> {
    let database = DatabasePool::connect(&config.database).await?;
    let redis = RedisStore::connect(&config.redis)?;
    let ai_clients = AiServiceClients::new(&config.ai_services)?;
    let repositories = RepositoryContainer::new(database.clone());
    let services = ServiceContainer::new(&repositories, config, redis.clone())?;
    let ai_public_service = Arc::new(LiveAiPublicService::new(&repositories, ai_clients.clone()));

    Ok(ApiState::new(
        config.clone(),
        Some(database),
        Some(redis),
        ai_clients,
        Some(ai_public_service),
        Some(repositories),
        Some(services),
    ))
}
