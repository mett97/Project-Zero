use anyhow::Result;
use async_trait::async_trait;

use crate::context::WorkerContext;

#[async_trait]
pub trait JobRunner {
    async fn tick(&self, context: &WorkerContext) -> Result<()>;
}
