use serde::Serialize;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
pub struct ConversationRealtimeMetadata {
    pub shop_conversations_channel: String,
    pub conversation_channel: String,
    pub presence_channel: String,
    pub typing_event: &'static str,
}

impl ConversationRealtimeMetadata {
    pub fn new(shop_id: Uuid, conversation_id: Uuid) -> Self {
        Self {
            shop_conversations_channel: shop_conversations_channel(shop_id),
            conversation_channel: conversation_channel(conversation_id),
            presence_channel: conversation_presence_channel(conversation_id),
            typing_event: "typing",
        }
    }
}

pub fn shop_conversations_channel(shop_id: Uuid) -> String {
    format!("shop:{shop_id}:conversations")
}

pub fn conversation_channel(conversation_id: Uuid) -> String {
    format!("conversation:{conversation_id}")
}

pub fn conversation_presence_channel(conversation_id: Uuid) -> String {
    format!("conversation:{conversation_id}:presence")
}
