pub mod ai_requests;
pub mod attachments;
pub mod conversations;
pub mod customers;
pub mod messages;
pub mod operators;
pub mod products;
pub mod realtime_events;
pub mod shops;
pub mod storefront_session_events;
pub mod webhooks;

use shared_db::DatabasePool;

pub use ai_requests::{AiRequestRepository, NewAiRequestRecord};
pub use attachments::{AttachmentRepository, CreateAttachmentRecord};
pub use conversations::{
    ConversationRepository, CreateConversationRecord, UpdateConversationRecord,
};
pub use customers::{CustomerRepository, UpsertCustomerRecord};
pub use messages::{CreateMessageRecord, MessageRepository};
pub use operators::{OperatorRepository, UpsertEmbeddedOperatorRecord};
pub use products::{
    ProductCardSource, ProductEmbeddingCandidate, ProductRepository, ProductSearchCursor,
    ProductSearchRecord, ProductSort, UpsertProductCollectionRecord, UpsertProductRecord,
    UpsertProductVariantRecord,
};
pub use realtime_events::{CreateRealtimeEventRecord, RealtimeEventRepository};
pub use shops::{ShopRepository, UpsertShopInstallationRecord};
pub use storefront_session_events::{
    CreateStorefrontSessionEventRecord, StorefrontSessionEventRepository,
};
pub use webhooks::{NewWebhookEventRecord, WebhookRepository};

#[derive(Clone)]
pub struct RepositoryContainer {
    pub shops: ShopRepository,
    pub conversations: ConversationRepository,
    pub messages: MessageRepository,
    pub operators: OperatorRepository,
    pub attachments: AttachmentRepository,
    pub customers: CustomerRepository,
    pub products: ProductRepository,
    pub realtime_events: RealtimeEventRepository,
    pub storefront_session_events: StorefrontSessionEventRepository,
    pub webhooks: WebhookRepository,
    pub ai_requests: AiRequestRepository,
}

impl RepositoryContainer {
    pub fn new(database: DatabasePool) -> Self {
        Self {
            shops: ShopRepository::new(database.clone()),
            conversations: ConversationRepository::new(database.clone()),
            messages: MessageRepository::new(database.clone()),
            operators: OperatorRepository::new(database.clone()),
            attachments: AttachmentRepository::new(database.clone()),
            customers: CustomerRepository::new(database.clone()),
            products: ProductRepository::new(database.clone()),
            realtime_events: RealtimeEventRepository::new(database.clone()),
            storefront_session_events: StorefrontSessionEventRepository::new(database.clone()),
            webhooks: WebhookRepository::new(database.clone()),
            ai_requests: AiRequestRepository::new(database),
        }
    }
}
