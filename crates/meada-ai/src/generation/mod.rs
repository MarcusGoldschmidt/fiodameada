use async_trait::async_trait;
use meada_core::{ChatMessageRole, GenerationConfig, LlmResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RagCitation {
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
pub struct RagAnswer {
    pub answer: String,
    pub citations: Vec<RagCitation>,
    pub justification: String,
}

#[async_trait]
pub trait GenerationProvider: Send + Sync {
    fn model_name(&self) -> &str;
    async fn ask(&self, query: &str, context_blocks: &[(String, String)]) -> anyhow::Result<LlmResult<RagAnswer>>;
    async fn ask_with_history(
        &self,
        query: &str,
        history: &[(ChatMessageRole, String)],
        context_blocks: &[(String, String)],
    ) -> anyhow::Result<LlmResult<RagAnswer>>;
}

pub mod mock;
pub mod ollama;

pub use mock::MockGenerationProvider;
pub use ollama::OllamaGenerationProvider;

pub fn resolve_generation_provider(config: &GenerationConfig) -> Box<dyn GenerationProvider> {
    match config.provider.as_str() {
        "ollama" => Box::new(OllamaGenerationProvider::new(config.clone())),
        _ => Box::new(MockGenerationProvider::new(config.clone())),
    }
}
