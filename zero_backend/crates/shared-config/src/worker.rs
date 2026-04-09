use crate::{
    common::{
        ai_services_config, database_config, redis_config, runtime_config, shopify_config,
        supabase_config, AiServicesConfig, DatabaseConfig, RedisConfig, RuntimeConfig,
        ShopifyConfig, SupabaseConfig,
    },
    env::{parse_or_default, required, ConfigError},
};

#[derive(Clone, Debug)]
pub struct WorkerConfig {
    pub runtime: RuntimeConfig,
    pub database: DatabaseConfig,
    pub redis: RedisConfig,
    pub supabase: SupabaseConfig,
    pub shopify: ShopifyConfig,
    pub ai_services: AiServicesConfig,
    pub poll_interval_ms: u64,
    pub max_jobs_per_tick: usize,
    pub delayed_promotion_batch_size: usize,
    pub retry_base_delay_ms: u64,
    pub retry_max_delay_ms: u64,
    pub idempotency_ttl_seconds: u64,
    pub processing_lock_ttl_seconds: u64,
    pub dead_letter_max_entries: isize,
    pub queue_names: Vec<String>,
}

impl WorkerConfig {
    pub fn from_env() -> Result<Self, ConfigError> {
        Ok(Self {
            runtime: runtime_config(),
            database: database_config()?,
            redis: redis_config()?,
            supabase: supabase_config()?,
            shopify: shopify_config()?,
            ai_services: ai_services_config()?,
            poll_interval_ms: parse_or_default("WORKER_POLL_INTERVAL_MS", 5000)?,
            max_jobs_per_tick: parse_or_default("WORKER_MAX_JOBS_PER_TICK", 8)?,
            delayed_promotion_batch_size: parse_or_default(
                "WORKER_DELAYED_PROMOTION_BATCH_SIZE",
                32,
            )?,
            retry_base_delay_ms: parse_or_default("WORKER_RETRY_BASE_DELAY_MS", 1_000)?,
            retry_max_delay_ms: parse_or_default("WORKER_RETRY_MAX_DELAY_MS", 300_000)?,
            idempotency_ttl_seconds: parse_or_default("WORKER_IDEMPOTENCY_TTL_SECONDS", 86_400)?,
            processing_lock_ttl_seconds: parse_or_default(
                "WORKER_PROCESSING_LOCK_TTL_SECONDS",
                900,
            )?,
            dead_letter_max_entries: parse_or_default("WORKER_DEAD_LETTER_MAX_ENTRIES", 1_000)?,
            queue_names: required("WORKER_QUEUE_NAMES")?
                .split(',')
                .map(str::trim)
                .filter(|queue| !queue.is_empty())
                .map(str::to_owned)
                .collect(),
        })
    }
}
