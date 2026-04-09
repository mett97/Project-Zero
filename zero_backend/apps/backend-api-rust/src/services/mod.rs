pub mod access;
pub mod ai;
pub mod attachments;
pub mod cache;
pub mod conversations;
pub mod customer_sync;
pub mod customers;
pub mod jobs;
pub mod messages;
pub mod product_sync;
pub mod products;
pub mod realtime_auth;
pub mod security;
pub mod sessions;
pub mod shopify_auth;
pub mod shops;
pub mod sync_jobs;
pub mod webhooks;

use self::cache::AppCache;
pub use ai::{
    AiPublicService, IntentOrchestrationResult, LiveAiPublicService, NoopAiPublicService,
    ProductReindexOrchestrationResult, RecommendationOrchestrationResult,
    SemanticSearchOrchestrationResult,
};
pub use attachments::{AttachmentService, AttachmentUploadInput, ResolvedAttachment};
pub use conversations::{
    ConversationService, CreateConversationCommand, CreateConversationResult,
    ListConversationsParams, TypingEventAccepted, UpdateConversationCommand,
};
pub use customer_sync::{CustomerSyncResult, CustomerSyncService};
pub use customers::{CustomerService, ListCustomersParams};
pub use jobs::{JobEnqueuer, RedisJobEnqueuer};
pub use messages::{
    CreateTextMessageCommand, ListMessagesParams, MessageEnvelope, MessageService,
    ProductPushCommand,
};
pub use product_sync::{ProductReindexResult, ProductSyncResult, ProductSyncService};
pub use products::{ProductSearchFilters, ProductSearchPage, ProductService, ProductSort};
pub use sessions::{SessionClaims, SessionService};
pub use shopify_auth::{
    BeginInstallParams, CallbackValidationParams, OAuthStateStore, RedisOAuthStateStore,
    ShopifyAdminApi, ShopifyAuthService, ValidatedInstallCallback,
};
pub use shops::{ShopInstallationRecord, ShopService};
pub use sync_jobs::{BackgroundJob, EnqueuedJob};
pub use webhooks::{IncomingWebhookRequest, WebhookAcknowledgement, WebhookService};

use crate::clients::SupabaseStorageClient;
use crate::repositories::RepositoryContainer;
use anyhow::Result;
use shared_config::ApiConfig;
use shared_redis::RedisStore;
use shared_shopify::{AccessTokenCipher, AesGcmAccessTokenCipher, ShopifyClient};
use std::sync::Arc;

#[derive(Clone)]
pub struct ServiceContainer {
    pub shops: ShopService,
    pub conversations: ConversationService,
    pub messages: MessageService,
    pub attachments: AttachmentService,
    pub customers: CustomerService,
    pub products: ProductService,
    pub product_sync: ProductSyncService,
    pub customer_sync: CustomerSyncService,
    pub sessions: SessionService,
    pub shopify_auth: ShopifyAuthService,
    pub webhooks: WebhookService,
}

impl ServiceContainer {
    pub fn new(
        repositories: &RepositoryContainer,
        config: &ApiConfig,
        redis: RedisStore,
    ) -> Result<Self> {
        let app_cache = AppCache::new(redis.clone());
        let shop_service = ShopService::new(repositories.shops.clone(), Some(app_cache.clone()));
        let shopify_client = Arc::new(ShopifyClient::new(&config.shopify)?);
        let storage_client = SupabaseStorageClient::new(&config.supabase)?;
        let state_store = Arc::new(RedisOAuthStateStore::new(redis.clone()));
        let job_enqueuer = Arc::new(RedisJobEnqueuer::new(redis));
        let token_cipher: Arc<dyn AccessTokenCipher> =
            Arc::new(AesGcmAccessTokenCipher::from_base64_key(
                &config.shopify.access_token_encryption_key_base64,
            )?);
        let attachment_service = AttachmentService::new(
            repositories.conversations.clone(),
            repositories.messages.clone(),
            repositories.attachments.clone(),
            storage_client,
            config.supabase.clone(),
            job_enqueuer.clone(),
            config.shopify.sync_queue_name.clone(),
        );
        let product_sync = ProductSyncService::new(
            shop_service.clone(),
            repositories.products.clone(),
            app_cache.clone(),
            (*shopify_client).clone(),
            token_cipher.clone(),
        );
        let customer_sync = CustomerSyncService::new(
            shop_service.clone(),
            repositories.customers.clone(),
            repositories.conversations.clone(),
            (*shopify_client).clone(),
            token_cipher.clone(),
        );

        Ok(Self {
            shops: shop_service.clone(),
            conversations: ConversationService::new(
                repositories.conversations.clone(),
                repositories.realtime_events.clone(),
            ),
            messages: MessageService::new(
                repositories.conversations.clone(),
                repositories.messages.clone(),
                repositories.attachments.clone(),
                repositories.products.clone(),
                repositories.shops.clone(),
                attachment_service.clone(),
                job_enqueuer.clone(),
                config.shopify.sync_queue_name.clone(),
            ),
            attachments: attachment_service,
            customers: CustomerService::new(
                repositories.customers.clone(),
                job_enqueuer.clone(),
                config.shopify.sync_queue_name.clone(),
            ),
            products: ProductService::new(
                repositories.products.clone(),
                app_cache,
                job_enqueuer.clone(),
                config.shopify.sync_queue_name.clone(),
            ),
            product_sync,
            customer_sync,
            sessions: SessionService::new(config.shopify.api_secret.clone()),
            shopify_auth: ShopifyAuthService::new(
                config.shopify.clone(),
                shop_service.clone(),
                state_store,
                shopify_client,
                token_cipher,
            ),
            webhooks: WebhookService::new(
                config.shopify.api_secret.clone(),
                config.shopify.webhook_queue_name.clone(),
                shop_service,
                repositories.webhooks.clone(),
                job_enqueuer,
            ),
        })
    }
}
