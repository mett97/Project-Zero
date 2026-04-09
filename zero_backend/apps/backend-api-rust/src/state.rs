use shared_ai_clients::AiServiceClients;
use shared_config::ApiConfig;
use shared_db::DatabasePool;
use shared_redis::RedisStore;
use std::sync::Arc;

use crate::{
    repositories::RepositoryContainer,
    services::{ai::AiPublicService, NoopAiPublicService, ServiceContainer},
};

#[derive(Clone)]
pub struct ApiState {
    pub config: ApiConfig,
    pub database: Option<DatabasePool>,
    pub redis: Option<RedisStore>,
    pub ai_clients: AiServiceClients,
    pub ai_public_service: Option<Arc<dyn AiPublicService>>,
    pub repositories: Option<RepositoryContainer>,
    pub services: Option<ServiceContainer>,
}

impl ApiState {
    pub fn new(
        config: ApiConfig,
        database: Option<DatabasePool>,
        redis: Option<RedisStore>,
        ai_clients: AiServiceClients,
        ai_public_service: Option<Arc<dyn AiPublicService>>,
        repositories: Option<RepositoryContainer>,
        services: Option<ServiceContainer>,
    ) -> Self {
        Self {
            config,
            database,
            redis,
            ai_clients,
            ai_public_service,
            repositories,
            services,
        }
    }

    pub fn for_tests(config: ApiConfig) -> Self {
        let ai_clients = AiServiceClients::new(&config.ai_services).expect("test ai clients");
        Self::new(
            config,
            None,
            None,
            ai_clients,
            Some(Arc::new(NoopAiPublicService)),
            None,
            None,
        )
    }

    pub fn for_tests_with_ai(
        config: ApiConfig,
        ai_public_service: Arc<dyn AiPublicService>,
    ) -> Self {
        let ai_clients = AiServiceClients::new(&config.ai_services).expect("test ai clients");
        Self::new(
            config,
            None,
            None,
            ai_clients,
            Some(ai_public_service),
            None,
            None,
        )
    }
}
