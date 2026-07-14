use std::collections::HashMap;

use async_trait::async_trait;
use meada_core::{
    EntityCandidate, EntityCandidates, EntityType, ExtractionHints, RelationCandidate,
    RelationCandidates, RelationKind, ResolvedEntity, TextSpan, GraphExtractionConfig,
};
use regex::Regex;

use super::ExtractionProvider;

pub struct MockExtractionProvider {
    config: GraphExtractionConfig,
}

impl MockExtractionProvider {
    pub fn new(config: GraphExtractionConfig) -> Self {
        Self { config }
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
        _hints: &ExtractionHints,
    ) -> anyhow::Result<EntityCandidates> {
        let mut entities = Vec::new();
        let email_re = Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}").unwrap();
        for email in email_re.find_iter(text) {
            let local = email.as_str().split('@').next().unwrap_or("contact");
            entities.push(EntityCandidate {
                entity_type: EntityType::Person,
                name: local.to_string(),
                identifiers: HashMap::from([("email".to_string(), email.as_str().to_string())]),
                span: TextSpan {
                    start: email.start() as u32,
                    end: email.end() as u32,
                    text: email.as_str().to_string(),
                },
                confidence: 0.75,
            });
        }

        let cnpj_re = Regex::new(r"\b\d{2}\.\d{3}\.\d{3}/\d{4}-\d{2}\b").unwrap();
        for cnpj in cnpj_re.find_iter(text) {
            entities.push(EntityCandidate {
                entity_type: EntityType::Company,
                name: format!("Company {}", cnpj.as_str()),
                identifiers: HashMap::from([("cnpj".to_string(), cnpj.as_str().to_string())]),
                span: TextSpan {
                    start: cnpj.start() as u32,
                    end: cnpj.end() as u32,
                    text: cnpj.as_str().to_string(),
                },
                confidence: 0.7,
            });
        }

        Ok(EntityCandidates { entities })
    }

    async fn extract_relations(
        &self,
        text: &str,
        entities: &[ResolvedEntity],
        _hints: &ExtractionHints,
    ) -> anyhow::Result<RelationCandidates> {
        if entities.len() < 2 {
            return Ok(RelationCandidates {
                relations: Vec::new(),
            });
        }

        let lower = text.to_ascii_lowercase();
        let kind = if lower.contains("works at") || lower.contains(" trabalha ") {
            RelationKind::WorksAt
        } else if lower.contains("owns") || lower.contains(" possui ") {
            RelationKind::Owns
        } else {
            RelationKind::RelatedTo
        };

        Ok(RelationCandidates {
            relations: vec![RelationCandidate {
                kind,
                from_ref: entities[0].ref_id.clone(),
                to_ref: entities[1].ref_id.clone(),
                span: TextSpan {
                    start: 0,
                    end: text.len().min(120) as u32,
                    text: text.chars().take(120).collect(),
                },
                confidence: 0.65,
                justification: "Mock relation from co-occurring extracted entities".to_string(),
            }],
        })
    }
}
