use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};

use async_trait::async_trait;
use meada_core::{
    EntityCandidate, EntityCandidates, EntityType, ExtractionHints, GraphExtractionConfig,
    InvestigationHistory, InvestigationStep, LlmResult, RelationCandidate, RelationCandidates,
    RelationKind, ResolvedEntity, TextSpan,
};
use regex::Regex;
use serde_json::json;

use crate::llm_audit::mock_draft;

use super::investigator::RelationInvestigatorProvider;
use super::ExtractionProvider;

pub struct MockExtractionProvider {
    config: GraphExtractionConfig,
}

impl MockExtractionProvider {
    pub fn new(config: GraphExtractionConfig) -> Self {
        Self { config }
    }
}

/// Mock investigator: round 1 uses retrieve_chunks, round 2+ finishes with lexical relation.
pub struct MockRelationInvestigator {
    config: GraphExtractionConfig,
    round: AtomicU32,
}

impl MockRelationInvestigator {
    pub fn new(config: GraphExtractionConfig) -> Self {
        Self {
            config,
            round: AtomicU32::new(0),
        }
    }
}

#[async_trait]
impl ExtractionProvider for MockExtractionProvider {
    fn model_name(&self) -> &str {
        &self.config.model
    }

    async fn extract_entities(
        &self,
        text: &str,
        hints: &ExtractionHints,
    ) -> anyhow::Result<LlmResult<EntityCandidates>> {
        let mut entities = Vec::new();
        let email_re = Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}").unwrap();
        for email in email_re.find_iter(text) {
            let local = email.as_str().split('@').next().unwrap_or("contact");
            entities.push(EntityCandidate {
                entity_type: EntityType::Person,
                name: local.to_string(),
                identifiers: HashMap::from([("email".to_string(), email.as_str().to_string())]),
                span: Some(TextSpan {
                    start: email.start() as u32,
                    end: email.end() as u32,
                    text: email.as_str().to_string(),
                }),
                confidence: Some(0.75),
            });
        }

        let cnpj_re = Regex::new(r"\b\d{2}\.\d{3}\.\d{3}/\d{4}-\d{2}\b").unwrap();
        for cnpj in cnpj_re.find_iter(text) {
            entities.push(EntityCandidate {
                entity_type: EntityType::Company,
                name: format!("Company {}", cnpj.as_str()),
                identifiers: HashMap::from([("cnpj".to_string(), cnpj.as_str().to_string())]),
                span: Some(TextSpan {
                    start: cnpj.start() as u32,
                    end: cnpj.end() as u32,
                    text: cnpj.as_str().to_string(),
                }),
                confidence: Some(0.7),
            });
        }

        let value = EntityCandidates { entities };
        let prompt = format!(
            "mock extract_entities\ncase={}\nevidence={}\ntext:\n{text}",
            hints.case_id, hints.evidence_id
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

    async fn extract_relations(
        &self,
        text: &str,
        entities: &[ResolvedEntity],
        hints: &ExtractionHints,
    ) -> anyhow::Result<LlmResult<RelationCandidates>> {
        if entities.len() < 2 {
            let value = RelationCandidates {
                relations: Vec::new(),
            };
            let prompt = format!(
                "mock extract_relations\ncase={}\nevidence={}\ntext:\n{text}",
                hints.case_id, hints.evidence_id
            );
            let call = mock_draft(
                "mock",
                &self.config.model,
                Some(self.config.temperature),
                prompt,
                serde_json::to_value(&value)?,
            );
            return Ok(LlmResult::ok(value, call));
        }

        let lower = text.to_ascii_lowercase();
        let kind = if lower.contains("works at") || lower.contains(" trabalha ") {
            RelationKind::WorksAt
        } else if lower.contains("owns") || lower.contains(" possui ") {
            RelationKind::Owns
        } else {
            RelationKind::RelatedTo
        };

        let (from_ref, to_ref) = orient_mock_pair(entities, kind.clone());

        let value = RelationCandidates {
            relations: vec![RelationCandidate {
                kind,
                from_ref,
                to_ref,
                span: Some(TextSpan {
                    start: 0,
                    end: text.len().min(120) as u32,
                    text: text.chars().take(120).collect(),
                }),
                confidence: Some(0.65),
                justification: "Mock relation from co-occurring extracted entities".to_string(),
            }],
        };
        let prompt = format!(
            "mock extract_relations\ncase={}\nevidence={}\ntext:\n{text}",
            hints.case_id, hints.evidence_id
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

#[async_trait]
impl RelationInvestigatorProvider for MockRelationInvestigator {
    fn model_name(&self) -> &str {
        &self.config.model
    }

    async fn investigate_round(
        &self,
        round: u32,
        _max_rounds: u32,
        entities: &[ResolvedEntity],
        hints: &ExtractionHints,
        history: &InvestigationHistory,
    ) -> anyhow::Result<LlmResult<InvestigationStep>> {
        let _ = self.round.fetch_add(1, Ordering::SeqCst);

        let value = if round == 1 {
            let query = entities
                .iter()
                .map(|e| e.display_name.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            InvestigationStep::UseTool {
                reasoning: "Preciso buscar mais contexto nos chunks indexados".to_string(),
                tool: "retrieve_chunks".to_string(),
                args: json!({ "query": query }),
            }
        } else {
            let text = history.seed_context.to_ascii_lowercase();
            let kind = if text.contains("works at") || text.contains(" trabalha ") {
                RelationKind::WorksAt
            } else if text.contains("owns") || text.contains(" possui ") {
                RelationKind::Owns
            } else {
                RelationKind::RelatedTo
            };

            if entities.len() < 2 {
                InvestigationStep::Finish {
                    reasoning: "Sem entidades suficientes para relação".to_string(),
                    relations: vec![],
                }
            } else {
                let (from_ref, to_ref) = orient_mock_pair(entities, kind.clone());
                InvestigationStep::Finish {
                    reasoning: "Relação inferida do contexto seed após busca".to_string(),
                    relations: vec![RelationCandidate {
                        kind,
                        from_ref,
                        to_ref,
                        span: Some(TextSpan {
                            start: 0,
                            end: history.seed_context.len().min(120) as u32,
                            text: history.seed_context.chars().take(120).collect(),
                        }),
                        confidence: Some(0.7),
                        justification: "Mock investigator finish after tool round".to_string(),
                    }],
                }
            }
        };

        let prompt = format!(
            "mock investigate_round round={round}\ncase={}\nevidence={}\nseed:\n{}",
            hints.case_id, hints.evidence_id, history.seed_context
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

fn orient_mock_pair(entities: &[ResolvedEntity], kind: RelationKind) -> (String, String) {
    match kind {
        RelationKind::WorksAt | RelationKind::Owns => {
            if entities[0].entity_type == EntityType::Person {
                (
                    entities[0].ref_id.clone(),
                    entities[1].ref_id.clone(),
                )
            } else {
                (
                    entities[1].ref_id.clone(),
                    entities[0].ref_id.clone(),
                )
            }
        }
        _ => (
            entities[0].ref_id.clone(),
            entities[1].ref_id.clone(),
        ),
    }
}
