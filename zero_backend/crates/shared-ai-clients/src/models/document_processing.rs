use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentInlineSource {
    pub source_type: String,
    pub file_name: Option<String>,
    pub mime_type: Option<String>,
    pub text_content: Option<String>,
    pub base64_content: Option<String>,
    pub encoding: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentStorageSource {
    pub source_type: String,
    pub bucket: Option<String>,
    pub path: String,
    pub file_name: Option<String>,
    pub mime_type: Option<String>,
    pub local_file_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DocumentSource {
    Inline(DocumentInlineSource),
    Storage(DocumentStorageSource),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentExtractionRequest {
    pub document_id: Option<String>,
    pub source: Option<DocumentSource>,
    pub file_name: Option<String>,
    pub mime_type: Option<String>,
    pub text_content: Option<String>,
    pub base64_content: Option<String>,
    pub encoding: Option<String>,
    pub bucket: Option<String>,
    pub path: Option<String>,
    pub local_file_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentExtractionMetadata {
    pub content_bytes: usize,
    pub extracted_text_length: usize,
    pub normalized_text_length: usize,
    pub extraction_method: String,
    pub used_ocr: bool,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentExtractionResponse {
    pub document_id: Option<String>,
    pub status: String,
    pub extracted_text: String,
    pub normalized_text: String,
    #[serde(default)]
    pub warnings: Vec<String>,
    pub metadata: DocumentExtractionMetadata,
}
