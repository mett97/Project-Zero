use crate::{
    error::{ApiError, ApiResult},
    guards::AuthenticatedActor,
    repositories::CustomerRepository,
    services::{
        access::require_operator,
        jobs::JobEnqueuer,
        sync_jobs::{BackgroundJob, BackgroundJobEnvelope, EnqueuedJob},
    },
};
use shared_domain::Customer;
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ListCustomersParams {
    pub shop_id: Uuid,
    pub limit: i64,
}

#[derive(Clone)]
pub struct CustomerService {
    repository: CustomerRepository,
    job_enqueuer: Arc<dyn JobEnqueuer>,
    sync_queue_name: String,
}

impl CustomerService {
    pub fn new(
        repository: CustomerRepository,
        job_enqueuer: Arc<dyn JobEnqueuer>,
        sync_queue_name: String,
    ) -> Self {
        Self {
            repository,
            job_enqueuer,
            sync_queue_name,
        }
    }

    pub async fn get_by_id(
        &self,
        actor: &AuthenticatedActor,
        customer_id: Uuid,
    ) -> ApiResult<Customer> {
        require_operator(actor)?;

        self.repository
            .find_by_id(actor.shop_id, customer_id)
            .await?
            .ok_or_else(|| ApiError::NotFound(format!("customer `{customer_id}` not found")))
    }

    pub async fn get_by_shopify_id(
        &self,
        actor: &AuthenticatedActor,
        shopify_customer_id: &str,
    ) -> ApiResult<Customer> {
        require_operator(actor)?;

        self.repository
            .find_by_shopify_id(actor.shop_id, shopify_customer_id)
            .await?
            .ok_or_else(|| {
                ApiError::NotFound(format!("customer `{shopify_customer_id}` not found"))
            })
    }

    pub async fn list_by_shop(
        &self,
        actor: &AuthenticatedActor,
        params: ListCustomersParams,
    ) -> ApiResult<Vec<Customer>> {
        require_operator(actor)?;
        self.repository
            .list_by_shop(params.shop_id, params.limit)
            .await
            .map_err(Into::into)
    }

    pub async fn enqueue_full_sync(&self, actor: &AuthenticatedActor) -> ApiResult<EnqueuedJob> {
        require_operator(actor)?;
        self.enqueue_job(BackgroundJob::CustomerSync {
            shop_id: actor.shop_id,
            customer_reference: None,
            reason: Some("manual".to_owned()),
        })
        .await
    }

    pub async fn enqueue_single_sync(
        &self,
        actor: &AuthenticatedActor,
        customer_reference: String,
    ) -> ApiResult<EnqueuedJob> {
        require_operator(actor)?;

        if customer_reference.trim().is_empty() {
            return Err(ApiError::validation("customer_reference cannot be empty"));
        }

        self.enqueue_job(BackgroundJob::CustomerSync {
            shop_id: actor.shop_id,
            customer_reference: Some(customer_reference),
            reason: Some("manual".to_owned()),
        })
        .await
    }

    async fn enqueue_job(&self, job: BackgroundJob) -> ApiResult<EnqueuedJob> {
        let envelope = BackgroundJobEnvelope::new(job);
        let job_type = envelope.job_type().to_owned();

        self.job_enqueuer
            .enqueue(
                &self.sync_queue_name,
                serde_json::to_value(&envelope)
                    .map_err(|error| ApiError::Internal(error.into()))?,
            )
            .await
            .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?;

        Ok(EnqueuedJob {
            job_id: envelope.job_id,
            queue_name: self.sync_queue_name.clone(),
            job_type,
            correlation_id: envelope.correlation_id,
            enqueued_at: envelope.enqueued_at,
        })
    }
}
