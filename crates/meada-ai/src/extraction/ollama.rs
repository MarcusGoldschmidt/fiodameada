use async_trait::async_trait;
use meada_core::{
    EntityCandidates, ExtractionHints, GraphExtractionConfig, LlmResult, RelationCandidates,
    ResolvedEntity, parse_llm_entity_candidates, parse_llm_relation_candidates,
};
use serde::Deserialize;
use serde_json::Value;
use std::time::Instant;

use crate::llm_audit::{ollama_draft, ollama_error_draft};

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
        let static_section = hints
            .static_entities_summary
            .as_deref()
            .unwrap_or("(nenhuma)");

        format!(
            "Você é um analista investigativo extraindo entidades de evidências de um caso. \
             Regras:\n\
             - Extraia apenas entidades com evidência literal no texto (span.text deve citar o trecho verbatim).\n\
             - Tipos permitidos: person, company, organization, document, location, value.\n\
             - Não duplique entidades já extraídas estaticamente (lista abaixo).\n\
             - span e confidence são opcionais no JSON; entidades sem confidence são ignoradas.\n\
             - span inválido ou ausente é descartado silenciosamente.\n\
             - confidence reflete a força da evidência (0.0-1.0) quando presente.\n\
             - identifiers opcionais: email, cpf, cnpj, cep, url.\n\
             Retorne JSON {{\"entities\":[{{\
             \"entity_type\":\"person|company|organization|document|location|value\",\
             \"name\":\"...\",\
             \"identifiers\":{{\"email\":\"...\"}},\
             \"span\":{{\"start\":0,\"end\":0,\"text\":\"...\"}},\
             \"confidence\":0.0\
             }}]}}.\n\
             Caso: {case_id}\n\
             Evidência: {evidence_id}\n\
             Artefato: {artifact_id}\n\n\
             Entidades já extraídas (estático):\n{static_section}\n\n\
             Texto:\n{text}\n\
             JSON:",
            case_id = hints.case_id,
            evidence_id = hints.evidence_id,
            artifact_id = hints.artifact_id.as_deref().unwrap_or("-"),
            static_section = static_section,
            text = text,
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

        let static_section = hints
            .static_relations_summary
            .as_deref()
            .unwrap_or("(nenhuma)");

        format!(
            "Você é um analista investigativo sugerindo relações entre entidades conhecidas. \
             Regras:\n\
             - Proponha relações apenas com evidência literal no texto.\n\
             - Use apenas as refs listadas; não invente entidades.\n\
             - Não repita relações já extraídas estaticamente.\n\
             - Direções esperadas:\n\
               WorksAt: Person→Company/Organization\n\
               Owns: Person/Company→Company/Document\n\
               PartyTo: Person/Company→Document/Event\n\
               LocatedAt: Person/Company/Document→Location\n\
               HasValue: Person/Company→Value\n\
               Mentions: Person/Company→Document/URL\n\
               AppearsIn: Document/Person→Document\n\
               RelatedTo: qualquer par quando não houver tipo específico\n\
             - justification deve citar a fonte (trecho, metadata, etc.).\n\
             - span e confidence são opcionais no JSON; relações sem confidence são ignoradas.\n\
             - span inválido ou ausente é descartado silenciosamente.\n\
             - confidence reflete a força da evidência (0.0-1.0) quando presente.\n\
             Retorne JSON {{\"relations\":[{{\
             \"kind\":\"WorksAt|Owns|Mentions|AppearsIn|PartyTo|HasValue|Involves|LocatedAt|RelatedTo\",\
             \"from_ref\":\"...\",\
             \"to_ref\":\"...\",\
             \"span\":{{\"start\":0,\"end\":0,\"text\":\"...\"}},\
             \"confidence\":0.0,\
             \"justification\":\"...\"\
             }}]}}.\n\
             Caso: {case_id}\n\
             Evidência: {evidence_id}\n\
             Entidades:\n{entity_list}\n\n\
             Relações já extraídas (estático):\n{static_section}\n\n\
             Texto:\n{text}\n\
             JSON:",
            case_id = hints.case_id,
            evidence_id = hints.evidence_id,
            entity_list = entity_list,
            static_section = static_section,
            text = text,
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
    ) -> anyhow::Result<LlmResult<EntityCandidates>> {
        let prompt = Self::entity_prompt(text, hints);
        let llm = self.generate_json(&prompt).await?;
        let mut call = llm
            .call
            .expect("generate_json always provides draft");
        match llm.value {
            Err(err) => return Ok(LlmResult::err(err, Some(call))),
            Ok(raw) => {
                let value = parse_llm_entity_candidates(&raw)
                    .map_err(|err| anyhow::anyhow!("invalid entity JSON: {err}"));
                if let Ok(ref parsed) = value {
                    call.parsed_output = serde_json::to_value(parsed)?;
                }
                Ok(LlmResult {
                    value,
                    call: Some(call),
                })
            }
        }
    }

    async fn extract_relations(
        &self,
        text: &str,
        entities: &[ResolvedEntity],
        hints: &ExtractionHints,
    ) -> anyhow::Result<LlmResult<RelationCandidates>> {
        let prompt = Self::relation_prompt(text, entities, hints);
        let llm = self.generate_json(&prompt).await?;
        let mut call = llm
            .call
            .expect("generate_json always provides draft");
        match llm.value {
            Err(err) => return Ok(LlmResult::err(err, Some(call))),
            Ok(raw) => {
                let value = parse_llm_relation_candidates(&raw)
                    .map_err(|err| anyhow::anyhow!("invalid relation JSON: {err}"));
                if let Ok(ref parsed) = value {
                    call.parsed_output = serde_json::to_value(parsed)?;
                }
                Ok(LlmResult {
                    value,
                    call: Some(call),
                })
            }
        }
    }
}

impl OllamaExtractionProvider {
    pub(crate) async fn generate_json(&self, prompt: &str) -> anyhow::Result<LlmResult<String>> {
        let started = Instant::now();
        let error_draft = || {
            ollama_error_draft(
                "ollama",
                &self.config.model,
                Some(self.config.temperature),
                prompt,
                started,
            )
        };
        let url = format!(
            "{}/api/generate",
            self.config.base_url.trim_end_matches('/')
        );
        let response = match self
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
            .await
        {
            Ok(response) => match response.error_for_status() {
                Ok(response) => response,
                Err(err) => return Ok(LlmResult::err(err.into(), Some(error_draft()))),
            },
            Err(err) => return Ok(LlmResult::err(err.into(), Some(error_draft()))),
        };
        let body: OllamaGenerateResponse = match response.json().await {
            Ok(body) => body,
            Err(err) => return Ok(LlmResult::err(err.into(), Some(error_draft()))),
        };
        let parsed_output = serde_json::from_str::<Value>(&body.response)
            .unwrap_or_else(|_| Value::String(body.response.clone()));
        let call = ollama_draft(
            "ollama",
            &self.config.model,
            Some(self.config.temperature),
            prompt,
            &body.response,
            parsed_output,
            started,
        );
        Ok(LlmResult::ok(body.response, call))
    }
}
