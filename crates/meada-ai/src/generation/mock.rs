use async_trait::async_trait;
use meada_core::{ChatMessageRole, GenerationConfig, LlmResult};

use crate::llm_audit::mock_draft;

use super::{GenerationProvider, RagAnswer, RagCitation};

pub struct MockGenerationProvider {
    config: GenerationConfig,
}

impl MockGenerationProvider {
    pub fn new(config: GenerationConfig) -> Self {
        Self { config }
    }
}

#[async_trait]
impl GenerationProvider for MockGenerationProvider {
    fn model_name(&self) -> &str {
        &self.config.model
    }

    async fn ask(
        &self,
        query: &str,
        context_blocks: &[(String, String)],
    ) -> anyhow::Result<LlmResult<RagAnswer>> {
        self.ask_with_history(query, &[], context_blocks).await
    }

    async fn ask_with_history(
        &self,
        query: &str,
        history: &[(ChatMessageRole, String)],
        context_blocks: &[(String, String)],
    ) -> anyhow::Result<LlmResult<RagAnswer>> {
        let mut citations = Vec::new();
        let mut answer_parts = Vec::new();

        for (chunk_id, text) in context_blocks {
            if text.to_ascii_lowercase().contains(&query.to_ascii_lowercase())
                || query.split_whitespace().any(|term| {
                    !term.is_empty()
                        && text.to_ascii_lowercase().contains(&term.to_ascii_lowercase())
                })
            {
                citations.push(RagCitation {
                    chunk_id: chunk_id.clone(),
                    evidence_id: String::new(),
                    artifact_id: None,
                    quote: text.chars().take(160).collect(),
                    confidence: 0.75,
                    source_key: None,
                    entity_ids: Vec::new(),
                    relation_ids: Vec::new(),
                });
                answer_parts.push(text.chars().take(240).collect::<String>());
            }
        }

        let answer = if answer_parts.is_empty() {
            "No matching context found in indexed chunks.".to_string()
        } else {
            answer_parts.join(" ")
        };

        let value = RagAnswer {
            answer,
            citations,
            justification: format!(
                "Mock generation matched query terms against {} context blocks ({} history turns) using model {}",
                context_blocks.len(),
                history.len(),
                self.config.model
            ),
        };

        let prompt = format!(
            "mock ask\nquery={query}\ncontext_blocks={}\nhistory_turns={}",
            context_blocks.len(),
            history.len()
        );
        let call = mock_draft(
            "mock",
            &self.config.model,
            Some(self.config.temperature),
            prompt,
            serde_json::to_value(&value)?,
        );
        Ok(LlmResult::ok(value, call))
    }
}
