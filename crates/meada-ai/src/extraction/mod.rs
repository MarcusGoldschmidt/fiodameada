use async_trait::async_trait;
use meada_core::{
    EntityCandidates, ExtractionHints, LlmResult, RelationCandidates,
    ResolvedEntity,
};
use meada_core::GraphExtractionConfig;

#[async_trait]
pub trait ExtractionProvider: Send + Sync {
    fn model_name(&self) -> &str;
    async fn extract_entities(
        &self,
        text: &str,
        hints: &ExtractionHints,
    ) -> anyhow::Result<LlmResult<EntityCandidates>>;
    async fn extract_relations(
        &self,
        text: &str,
        entities: &[ResolvedEntity],
        hints: &ExtractionHints,
    ) -> anyhow::Result<LlmResult<RelationCandidates>>;
}

pub mod mock;
pub mod ollama;
pub mod investigator;
pub mod static_entities;
pub mod static_relations;

#[cfg(test)]
mod tests;

pub use investigator::{
    build_investigator_round_prompt, parse_investigation_step, resolve_relation_investigator,
    RelationInvestigatorProvider,
};
pub use mock::{MockExtractionProvider, MockRelationInvestigator};
pub use ollama::OllamaExtractionProvider;
pub use static_entities::{
    extract_static_entities, format_static_entity_summary, StaticEntityInput, StaticEntityOutput,
    StaticEntityOutputDraft,
};
pub use static_relations::{
    extract_static_relations, format_static_relation_summary, StaticArtifactView,
    StaticEndpoint, StaticEntityDraft, StaticEvidenceView, StaticMentionView, StaticRelationDraft,
    StaticRelationInput, StaticRelationOutput,
};

pub fn resolve_extraction_provider(config: &GraphExtractionConfig) -> Box<dyn ExtractionProvider> {
    match config.provider.as_str() {
        "ollama" => Box::new(OllamaExtractionProvider::new(config.clone())),
        _ => Box::new(MockExtractionProvider::new(config.clone())),
    }
}
