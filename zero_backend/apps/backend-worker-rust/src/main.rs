mod bootstrap;
mod context;
mod runner;

use anyhow::Result;
use shared_config::WorkerConfig;
use shared_telemetry::init_telemetry;

use crate::{
    bootstrap::build_context,
    runner::{JobRunner, QueueJobRunner},
};

const SERVICE_NAME: &str = "backend-worker-rust";

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();

    let config = WorkerConfig::from_env()?;
    let _sentry = init_telemetry(SERVICE_NAME, &config.runtime);
    let context = build_context(config).await?;
    let runner = QueueJobRunner::new();

    run_loop(&runner, context).await
}

async fn run_loop<R>(runner: &R, context: crate::context::WorkerContext) -> Result<()>
where
    R: JobRunner + Sync,
{
    let mut interval = tokio::time::interval(std::time::Duration::from_millis(
        context.config.poll_interval_ms,
    ));

    loop {
        tokio::select! {
            _ = interval.tick() => {
                if let Err(error) = runner.tick(&context).await {
                    tracing::error!(
                        service = SERVICE_NAME,
                        error = %error,
                        "worker tick failed"
                    );
                    sentry::capture_message(&format!("worker tick failed: {error}"), sentry::Level::Error);
                }
            }
            _ = tokio::signal::ctrl_c() => {
                tracing::info!(service = SERVICE_NAME, "shutdown signal received");
                break;
            }
        }
    }

    Ok(())
}
