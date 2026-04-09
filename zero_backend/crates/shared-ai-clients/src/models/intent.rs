use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentMessageInput {
    pub sender_type: String,
    pub message_type: String,
    pub body_text: Option<String>,
    #[serde(default)]
    pub payload: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentAnalysisRequest {
    pub conversation_id: Option<String>,
    pub shop_id: Option<String>,
    pub customer_id: Option<String>,
    pub message_id: Option<String>,
    pub message: Option<String>,
    #[serde(default)]
    pub messages: Vec<IntentMessageInput>,
    pub locale: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ExtractedSignals {
    #[serde(default)]
    pub size_tokens: Vec<String>,
    #[serde(default)]
    pub material_tokens: Vec<String>,
    #[serde(default)]
    pub gift_terms: Vec<String>,
    #[serde(default)]
    pub recipient_terms: Vec<String>,
    #[serde(default)]
    pub occasion_terms: Vec<String>,
    #[serde(default)]
    pub availability_terms: Vec<String>,
    #[serde(default)]
    pub comparison_terms: Vec<String>,
    #[serde(default)]
    pub discovery_terms: Vec<String>,
    #[serde(default)]
    pub question_terms: Vec<String>,
    #[serde(default)]
    pub mentioned_entities: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentScore {
    pub intent: String,
    pub score: f64,
    pub confidence: f64,
    #[serde(default)]
    pub matched_signals: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentAnalysisResponse {
    pub primary_intent: String,
    pub confidence: f64,
    pub normalized_text: String,
    #[serde(default)]
    pub ranked_intents: Vec<IntentScore>,
    pub extracted_signals: ExtractedSignals,
}
