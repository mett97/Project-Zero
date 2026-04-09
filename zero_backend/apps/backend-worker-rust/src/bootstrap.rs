use anyhow::Result;
use backend_api_rust::{
    repositories::RepositoryContainer,
    services::{cache::AppCache, ServiceContainer},
};
use shared_ai_clients::AiServiceClients;
use shared_config::{ApiConfig, ServerConfig, WorkerConfig};
use shared_db::DatabasePool;
use shared_redis::RedisStore;

use crate::context::WorkerContext;

pub async fn build_context(config: WorkerConfig) -> Result<WorkerContext> {
    let database = DatabasePool::connect(&config.database).await?;
    let redis = RedisStore::connect(&config.redis)?;
    let cache = AppCache::new(redis.clone());
    let ai_clients = AiServiceClients::new(&config.ai_services)?;
    let test_security = ApiConfig::for_tests().security;
    let api_config = ApiConfig {
        runtime: config.runtime.clone(),
        server: ServerConfig {
            host: "0.0.0.0".to_owned(),
            port: 0,
        },
        security: test_security,
        database: config.database.clone(),
        redis: config.redis.clone(),
        supabase: config.supabase.clone(),
        shopify: config.shopify.clone(),
        ai_services: config.ai_services.clone(),
    };
    let repositories = RepositoryContainer::new(database.clone());
    let services = ServiceContainer::new(&repositories, &api_config, redis.clone())?;

    Ok(WorkerContext {
        config,
        redis,
        cache,
        ai_clients,
        repositories,
        services,
    })
}
