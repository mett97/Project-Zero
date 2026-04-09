use anyhow::Result;
use async_trait::async_trait;
use serde_json::Value;
use shared_redis::RedisStore;

#[async_trait]
pub trait JobEnqueuer: Send + Sync {
    async fn enqueue(&self, queue_name: &str, payload: Value) -> Result<()>;
}

#[derive(Clone)]
pub struct RedisJobEnqueuer {
    redis: RedisStore,
}

impl RedisJobEnqueuer {
    pub fn new(redis: RedisStore) -> Self {
        Self { redis }
    }
}

#[async_trait]
impl JobEnqueuer for RedisJobEnqueuer {
    async fn enqueue(&self, queue_name: &str, payload: Value) -> Result<()> {
        self.redis.enqueue_json(queue_name, &payload).await
    }
}
