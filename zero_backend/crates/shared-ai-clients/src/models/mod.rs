pub mod document_processing;
pub mod embeddings;
pub mod intent;
pub mod recommendations;
pub mod semantic_search;

pub use document_processing::{
    DocumentExtractionMetadata, DocumentExtractionRequest, DocumentExtractionResponse,
    DocumentInlineSource, DocumentSource, DocumentStorageSource,
};
pub use embeddings::{
    EmbeddedProduct, ProductEmbeddingBatchRequest, ProductEmbeddingBatchResponse,
    ProductEmbeddingInput, QueryEmbeddingRequest, QueryEmbeddingResponse, VariantEmbeddingInput,
    WorkerEmbeddingRequest, WorkerEmbeddingResponse,
};
pub use intent::{
    ExtractedSignals, IntentAnalysisRequest, IntentAnalysisResponse, IntentMessageInput,
    IntentScore,
};
pub use recommendations::{
    RecommendationCustomerContext, RecommendationItem, RecommendationMessageInput,
    RecommendationRequest, RecommendationResponse, RecommendationShopContext,
    SessionRecommendationRequest,
};
pub use semantic_search::{
    SemanticSearchFilters, SemanticSearchItem, SemanticSearchRequest, SemanticSearchResponse,
};
