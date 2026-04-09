use anyhow::Result;
use async_trait::async_trait;
use backend_api_rust::services::sync_jobs::BackgroundJobEnvelope;
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::{
    context::WorkerContext,
    runner::{
        job_runner::JobRunner,
        processors::{compute_backoff_delay_ms, dispatch_job, JobCompletion, ProcessError},
    },
};

#[derive(Default)]
pub struct QueueJobRunner;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DeadLetterJob {
    queue_name: String,
    failed_at: chrono::DateTime<chrono::Utc>,
    error_message: String,
    fatal: bool,
    envelope: BackgroundJobEnvelope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FailureDisposition {
    Retry,
    DeadLetter,
}

impl QueueJobRunner {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl JobRunner for QueueJobRunner {
    async fn tick(&self, context: &WorkerContext) -> Result<()> {
        context.redis.ready().await?;
        self.promote_due_jobs(context).await?;

        for _ in 0..context.config.max_jobs_per_tick {
            let Some((queue_name, envelope)) = context
                .redis
                .dequeue_json_from_queues::<BackgroundJobEnvelope>(&context.config.queue_names)
                .await?
            else {
                break;
            };

            if let Err(error) = self.process_envelope(context, &queue_name, envelope).await {
                tracing::error!(error = %error, queue_name, "failed to process job envelope");
                sentry::capture_message(
                    &format!("failed to process job envelope on {queue_name}: {error}"),
                    sentry::Level::Error,
                );
            }
        }

        Ok(())
    }
}

impl QueueJobRunner {
    async fn promote_due_jobs(&self, context: &WorkerContext) -> Result<()> {
        let now_millis = Utc::now().timestamp_millis();
        for queue_name in &context.config.queue_names {
            let promoted = context
                .redis
                .promote_due_jobs(
                    queue_name,
                    now_millis,
                    context.config.delayed_promotion_batch_size,
                )
                .await?;
            if promoted > 0 {
                tracing::info!(queue_name, promoted, "promoted delayed jobs");
            }
        }

        Ok(())
    }

    async fn process_envelope(
        &self,
        context: &WorkerContext,
        queue_name: &str,
        envelope: BackgroundJobEnvelope,
    ) -> Result<()> {
        let span = tracing::info_span!(
            "worker_job",
            queue_name,
            job_id = %envelope.job_id,
            job_type = envelope.job_type(),
            attempt = envelope.attempt,
            max_attempts = envelope.max_attempts,
            correlation_id = %envelope.correlation_id,
            request_id = ?envelope.request_id,
            idempotency_key = ?envelope.idempotency_key,
        );
        let _entered = span.enter();

        if let Some(idempotency_key) = &envelope.idempotency_key {
            if context
                .redis
                .exists(&idempotency_done_key(idempotency_key))
                .await?
            {
                tracing::info!("skipping already-completed idempotent job");
                return Ok(());
            }

            let acquired = context
                .redis
                .set_if_absent_with_ttl(
                    &processing_lock_key(idempotency_key),
                    &envelope.job_id.to_string(),
                    context.config.processing_lock_ttl_seconds,
                )
                .await?;

            if !acquired {
                let delayed_at =
                    Utc::now() + Duration::milliseconds(context.config.retry_base_delay_ms as i64);
                let scheduled = envelope.clone().schedule_at(delayed_at);
                context
                    .redis
                    .enqueue_delayed_json(queue_name, delayed_at.timestamp_millis(), &scheduled)
                    .await?;
                tracing::info!("job lock already held, rescheduled without increment");
                return Ok(());
            }
        }

        let timeout = std::time::Duration::from_millis(envelope.timeout_ms);
        let execution_result =
            tokio::time::timeout(timeout, dispatch_job(context, queue_name, &envelope)).await;

        if let Some(idempotency_key) = &envelope.idempotency_key {
            context
                .redis
                .delete(&processing_lock_key(idempotency_key))
                .await?;
        }

        match execution_result {
            Ok(Ok(JobCompletion::Completed | JobCompletion::Skipped)) => {
                self.mark_completed(context, &envelope).await?;
                tracing::info!("job completed");
                Ok(())
            }
            Ok(Err(error)) => {
                self.handle_failure(context, queue_name, envelope, error)
                    .await
            }
            Err(_) => {
                self.handle_failure(
                    context,
                    queue_name,
                    envelope,
                    ProcessError::retryable(anyhow::anyhow!("job timed out")),
                )
                .await
            }
        }
    }

    async fn mark_completed(
        &self,
        context: &WorkerContext,
        envelope: &BackgroundJobEnvelope,
    ) -> Result<()> {
        if let Some(idempotency_key) = &envelope.idempotency_key {
            context
                .redis
                .set_string_with_ttl(
                    &idempotency_done_key(idempotency_key),
                    &envelope.job_id.to_string(),
                    context.config.idempotency_ttl_seconds,
                )
                .await?;
        }

        Ok(())
    }

    async fn handle_failure(
        &self,
        context: &WorkerContext,
        queue_name: &str,
        envelope: BackgroundJobEnvelope,
        error: ProcessError,
    ) -> Result<()> {
        let message = error.message();
        let disposition = failure_disposition(&envelope, &error);

        sentry::with_scope(
            |scope| {
                scope.set_tag("job_id", envelope.job_id.to_string());
                scope.set_tag("job_type", envelope.job_type());
                scope.set_tag("queue_name", queue_name);
                scope.set_extra("attempt".into(), (envelope.attempt as i64).into());
            },
            || {
                sentry::capture_message(
                    &format!("worker job failed: {message}"),
                    if error.is_retryable() {
                        sentry::Level::Warning
                    } else {
                        sentry::Level::Error
                    },
                );
            },
        );

        match disposition {
            FailureDisposition::Retry => {
                let next_attempt = envelope.attempt + 1;
                let delay_ms = compute_backoff_delay_ms(
                    context.config.retry_base_delay_ms,
                    context.config.retry_max_delay_ms,
                    next_attempt,
                );
                let delayed_at = Utc::now() + Duration::milliseconds(delay_ms as i64);
                let retry_envelope = envelope.retry_at(delayed_at);
                context
                    .redis
                    .enqueue_delayed_json(
                        queue_name,
                        delayed_at.timestamp_millis(),
                        &retry_envelope,
                    )
                    .await?;
                tracing::warn!(
                    error = message,
                    delay_ms,
                    attempt = retry_envelope.attempt,
                    max_attempts = retry_envelope.max_attempts,
                    "job failed, scheduled retry"
                );
            }
            FailureDisposition::DeadLetter => {
                let dead_letter = DeadLetterJob {
                    queue_name: queue_name.to_owned(),
                    failed_at: Utc::now(),
                    error_message: message.clone(),
                    fatal: !error.is_retryable(),
                    envelope,
                };
                context
                    .redis
                    .push_dead_letter_json(queue_name, &dead_letter)
                    .await?;
                context
                    .redis
                    .trim_list(
                        &shared_redis::dead_letter_queue_key(queue_name),
                        context.config.dead_letter_max_entries,
                    )
                    .await?;
                tracing::error!(error = message, "job moved to dead letter queue");
            }
        }

        Ok(())
    }
}

fn idempotency_done_key(idempotency_key: &str) -> String {
    format!("worker:idempotency:done:{idempotency_key}")
}

fn processing_lock_key(idempotency_key: &str) -> String {
    format!("worker:idempotency:lock:{idempotency_key}")
}

fn failure_disposition(
    envelope: &BackgroundJobEnvelope,
    error: &ProcessError,
) -> FailureDisposition {
    if !error.is_retryable() || envelope.attempt + 1 >= envelope.max_attempts {
        FailureDisposition::DeadLetter
    } else {
        FailureDisposition::Retry
    }
}

#[cfg(test)]
mod tests {
    use backend_api_rust::services::sync_jobs::{BackgroundJob, BackgroundJobEnvelope};

    use super::{failure_disposition, FailureDisposition};
    use crate::runner::processors::ProcessError;

    #[test]
    fn retryable_errors_retry_before_max_attempts() {
        let envelope = BackgroundJobEnvelope {
            attempt: 0,
            max_attempts: 3,
            ..BackgroundJobEnvelope::new(BackgroundJob::FullCatalogSync {
                shop_id: uuid::Uuid::nil(),
            })
        };

        assert_eq!(
            failure_disposition(&envelope, &ProcessError::retryable(anyhow::anyhow!("boom"))),
            FailureDisposition::Retry
        );
    }

    #[test]
    fn fatal_errors_go_to_dead_letter() {
        let envelope = BackgroundJobEnvelope::new(BackgroundJob::CleanupJob {
            shop_id: None,
            scope: backend_api_rust::services::sync_jobs::CleanupScope::DeadLetter,
        });

        assert_eq!(
            failure_disposition(&envelope, &ProcessError::fatal(anyhow::anyhow!("fatal"))),
            FailureDisposition::DeadLetter
        );
    }
}
