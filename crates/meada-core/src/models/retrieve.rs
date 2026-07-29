use serde::{Deserialize, Serialize};

use super::GraphContextHit;
use super::{LlmCallContext, LlmCallDraft};
use crate::models::Chunk;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RetrieveMode {
    Keyword,
    Semantic,
    Hybrid,
    HybridGraph,
    GlobalGraph,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RetrieveFilters {
    pub mime_type: Option<String>,
    pub source_kind: Option<String>,
    pub evidence_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetrieveRequest {
    pub query: String,
    pub mode: RetrieveMode,
    pub top_k: u32,
    #[serde(default)]
    pub filters: RetrieveFilters,
}

#[derive(Debug, Clone)]
pub struct RetrievedChunkHit {
    pub score: f64,
    pub chunk: Chunk,
    pub source_key: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RetrieveResponse {
    pub hits: Vec<RetrievedChunkHit>,
    pub graph_context: Vec<GraphContextHit>,
}

impl RetrieveResponse {
    pub fn chunks_only(hits: Vec<RetrievedChunkHit>) -> Self {
        Self {
            hits,
            graph_context: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RagCitationView {
    pub chunk_id: String,
    pub evidence_id: String,
    pub artifact_id: Option<String>,
    pub quote: String,
    pub confidence: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_key: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entity_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub relation_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RagAnswerView {
    pub answer: String,
    pub citations: Vec<RagCitationView>,
    pub justification: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AskToolingView {
    pub requested_mode: RetrieveMode,
    pub effective_mode: RetrieveMode,
    pub top_k: u32,
    pub model: String,
    pub justification: String,
    pub hits: Vec<ChunkHitView>,
    pub graph_context: Vec<GraphContextHit>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatAskResult {
    pub answer: RagAnswerView,
    pub tooling: AskToolingView,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub llm_call: Option<LlmCallDraft>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub llm_context: Option<LlmCallContext>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextSpanView {
    pub start: u32,
    pub end: u32,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkHitView {
    pub score: f64,
    pub text: String,
    pub chunk_id: String,
    pub evidence_id: String,
    pub artifact_id: Option<String>,
    pub source_key: String,
    pub span: TextSpanView,
}
