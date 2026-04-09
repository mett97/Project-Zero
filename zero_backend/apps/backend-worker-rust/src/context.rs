use backend_api_rust::{
    repositories::RepositoryContainer,
    services::{cache::AppCache, ServiceContainer},
};
use shared_ai_clients::AiServiceClients;
use shared_config::WorkerConfig;
use shared_redis::RedisStore;

#[derive(Clone)]
pub struct WorkerContext {
    pub config: WorkerConfig,
    pub redis: RedisStore,
    pub cache: AppCache,
    pub ai_clients: AiServiceClients,
    pub repositories: RepositoryContainer,
    pub services: ServiceContainer,
}
