use async_trait::async_trait;
use meada_core::{
    EntityCandidates, ExtractionHints, RelationCandidates, ResolvedEntity,
};
use meada_core::GraphExtractionConfig;

#[async_trait]
pub trait ExtractionProvider: Send + Sync {
    fn model_name(&self) -> &str;
    async fn extract_entities(
        &self,
        text: &str,
        hints: &ExtractionHints,
    ) -> anyhow::Result<EntityCandidates>;
    async fn extract_relations(
        &self,
        text: &str,
        entities: &[ResolvedEntity],
        hints: &ExtractionHints,
    ) -> anyhow::Result<RelationCandidates>;
}

pub mod mock;
pub mod ollama;

#[cfg(test)]
mod tests;

pub use mock::MockExtractionProvider;
pub use ollama::OllamaExtractionProvider;

pub fn resolve_extraction_provider(config: &GraphExtractionConfig) -> Box<dyn ExtractionProvider> {
    match config.provider.as_str() {
        "ollama" => Box::new(OllamaExtractionProvider::new(config.clone())),
        _ => Box::new(MockExtractionProvider::new(config.clone())),
    }
}
