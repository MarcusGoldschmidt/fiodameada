use async_trait::async_trait;
use meada_core::{
    EntityCandidates, ExtractionHints, GraphExtractionConfig, RelationCandidates, ResolvedEntity,
};
use serde::Deserialize;

use super::ExtractionProvider;

pub struct OllamaExtractionProvider {
    config: GraphExtractionConfig,
    client: reqwest::Client,
}

impl OllamaExtractionProvider {
    pub fn new(config: GraphExtractionConfig) -> Self {
        Self {
            config,
            client: reqwest::Client::new(),
        }
    }

    fn entity_prompt(text: &str, hints: &ExtractionHints) -> String {
        format!(
            "Extract entities from the investigation text. Return JSON {{\"entities\":[{{\
             \"entity_type\":\"person|company|organization\",\
             \"name\":\"...\",\
             \"identifiers\":{{\"email\":\"...\"}},\
             \"span\":{{\"start\":0,\"end\":0,\"text\":\"...\"}},\
             \"confidence\":0.0\
             }}]}}.\nCase: {}\nEvidence: {}\nArtifact: {}\n\nText:\n{}\nJSON:",
            hints.case_id,
            hints.evidence_id,
            hints.artifact_id.as_deref().unwrap_or("-"),
            text
        )
    }

    fn relation_prompt(
        text: &str,
        entities: &[ResolvedEntity],
        hints: &ExtractionHints,
    ) -> String {
        let entity_list = entities
            .iter()
            .map(|entity| {
                format!(
                    "- ref={} type={:?} name={}",
                    entity.ref_id, entity.entity_type, entity.display_name
                )
            })
            .collect::<Vec<_>>()
            .join("\n");

        format!(
            "Suggest relations between entities using only the text. \
             Return JSON {{\"relations\":[{{\
             \"kind\":\"WorksAt|Owns|RelatedTo|PartyTo|Involves\",\
             \"from_ref\":\"...\",\
             \"to_ref\":\"...\",\
             \"span\":{{\"start\":0,\"end\":0,\"text\":\"...\"}},\
             \"confidence\":0.0,\
             \"justification\":\"...\"\
             }}]}}.\nCase: {}\nEvidence: {}\nEntities:\n{}\n\nText:\n{}\nJSON:",
            hints.case_id,
            hints.evidence_id,
            entity_list,
            text
        )
    }
}

#[derive(Debug, Deserialize)]
struct OllamaGenerateResponse {
    response: String,
}

#[async_trait]
impl ExtractionProvider for OllamaExtractionProvider {
    fn model_name(&self) -> &str {
        &self.config.model
    }

    async fn extract_entities(
        &self,
        text: &str,
        hints: &ExtractionHints,
    ) -> anyhow::Result<EntityCandidates> {
        let body = self
            .generate_json(&Self::entity_prompt(text, hints))
            .await?;
        serde_json::from_str(&body).map_err(|err| anyhow::anyhow!("invalid entity JSON: {err}"))
    }

    async fn extract_relations(
        &self,
        text: &str,
        entities: &[ResolvedEntity],
        hints: &ExtractionHints,
    ) -> anyhow::Result<RelationCandidates> {
        let body = self
            .generate_json(&Self::relation_prompt(text, entities, hints))
            .await?;
        serde_json::from_str(&body).map_err(|err| anyhow::anyhow!("invalid relation JSON: {err}"))
    }
}

impl OllamaExtractionProvider {
    async fn generate_json(&self, prompt: &str) -> anyhow::Result<String> {
        let url = format!(
            "{}/api/generate",
            self.config.base_url.trim_end_matches('/')
        );
        let response = self
            .client
            .post(url)
            .json(&serde_json::json!({
                "model": self.config.model,
                "prompt": prompt,
                "stream": false,
                "format": "json",
                "options": {
                    "temperature": self.config.temperature,
                }
            }))
            .send()
            .await?
            .error_for_status()?;
        let body: OllamaGenerateResponse = response.json().await?;
        Ok(body.response)
    }
}
