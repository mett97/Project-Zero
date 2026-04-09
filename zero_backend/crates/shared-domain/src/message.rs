use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fmt, str::FromStr};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SenderType {
    Customer,
    Operator,
    System,
    Ai,
}

impl SenderType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Customer => "customer",
            Self::Operator => "operator",
            Self::System => "system",
            Self::Ai => "ai",
        }
    }
}

impl fmt::Display for SenderType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for SenderType {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "customer" => Ok(Self::Customer),
            "operator" => Ok(Self::Operator),
            "system" => Ok(Self::System),
            "ai" => Ok(Self::Ai),
            other => Err(format!("unsupported sender type `{other}`")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MessageType {
    Text,
    Attachment,
    ProductCards,
    SystemEvent,
}

impl MessageType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Attachment => "attachment",
            Self::ProductCards => "product_cards",
            Self::SystemEvent => "system_event",
        }
    }
}

impl fmt::Display for MessageType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for MessageType {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "text" => Ok(Self::Text),
            "attachment" => Ok(Self::Attachment),
            "product_cards" => Ok(Self::ProductCards),
            "system_event" => Ok(Self::SystemEvent),
            other => Err(format!("unsupported message type `{other}`")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: Uuid,
    pub shop_id: Uuid,
    pub conversation_id: Uuid,
    pub customer_id: Option<Uuid>,
    pub operator_id: Option<Uuid>,
    pub sender_type: SenderType,
    pub message_type: MessageType,
    pub body_text: Option<String>,
    pub payload: Value,
    pub metadata: Value,
    pub client_message_id: Option<Uuid>,
    pub sent_at: DateTime<Utc>,
    pub edited_at: Option<DateTime<Utc>>,
    pub deleted_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
