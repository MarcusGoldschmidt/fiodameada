pub mod chunking;
pub mod embedding;
pub mod extraction;
pub mod generation;
pub mod rag;
pub mod sources;
pub mod util;

pub use chunking::{ChunkInput, ChunkOutput, Chunker, TokenChunker};
pub use embedding::{EmbeddingProvider, MockEmbeddingProvider, OllamaEmbeddingProvider, resolve_embedding_provider};
pub use extraction::{
    ExtractionProvider, MockExtractionProvider, OllamaExtractionProvider, resolve_extraction_provider,
};
pub use generation::{GenerationProvider, MockGenerationProvider, OllamaGenerationProvider, RagAnswer, RagCitation, resolve_generation_provider};
pub use meada_core::{
    RetrieveFilters, RetrieveMode, RetrieveRequest, RetrieveResponse, RetrievedChunkHit,
};
pub use rag::{
    build_ask_response, build_ask_response_with_blocks, build_ask_response_with_history,
    fuse_hybrid, retrieve, retrieve_keyword, retrieve_semantic, to_answer_view,
};
pub use sources::{IndexableSource, chunk_sources, resolve_indexable_sources};
