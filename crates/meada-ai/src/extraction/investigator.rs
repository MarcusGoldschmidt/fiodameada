use async_trait::async_trait;
use meada_core::{
    ExtractionHints, GraphExtractionConfig, InvestigationHistory, InvestigationStep,
    LlmResult, ResolvedEntity,
};

use crate::util::record_id_key;

use super::mock::MockRelationInvestigator;
use super::ollama::OllamaExtractionProvider;

/// LLM provider for multi-round relation investigation.
#[async_trait]
pub trait RelationInvestigatorProvider: Send + Sync {
    fn model_name(&self) -> &str;

    async fn investigate_round(
        &self,
        round: u32,
        max_rounds: u32,
        entities: &[ResolvedEntity],
        hints: &ExtractionHints,
        history: &InvestigationHistory,
    ) -> anyhow::Result<LlmResult<InvestigationStep>>;
}

pub fn resolve_relation_investigator(
    config: &GraphExtractionConfig,
) -> Option<Box<dyn RelationInvestigatorProvider>> {
    if !config.investigator.enabled {
        return None;
    }
    match config.provider.as_str() {
        "ollama" => Some(Box::new(OllamaExtractionProvider::new(config.clone()))),
        "mock" => Some(Box::new(MockRelationInvestigator::new(config.clone()))),
        _ => None,
    }
}

pub fn parse_investigation_step(body: &str) -> anyhow::Result<InvestigationStep> {
    let mut step: InvestigationStep =
        serde_json::from_str(body).map_err(|err| anyhow::anyhow!("invalid investigation JSON: {err}"))?;
    if let InvestigationStep::Finish { relations, .. } = &mut step {
        relations.retain(|candidate| candidate.confidence.is_some());
    }
    Ok(step)
}

pub fn build_investigator_system_prompt() -> &'static str {
    "Você é um analista investigativo extraindo relações entre entidades conhecidas a partir de evidências de um caso. \
     Regras:\n\
     - Proponha relações apenas com evidência literal no contexto ou resultados de ferramentas.\n\
     - Use apenas as refs de entidade listadas; não invente novas entidades.\n\
     - Não repita relações já extraídas estaticamente (seção Relações estáticas).\n\
     - Tipos e direções esperadas:\n\
       WorksAt: Person→Company/Organization\n\
       Owns: Person/Company→Company/Document\n\
       PartyTo: Person/Company→Document/Event\n\
       LocatedAt: Person/Company/Document→Location\n\
       HasValue: Person/Company→Value\n\
       Mentions: Person/Company→Document\n\
       AppearsIn: Document/Person→Document\n\
       Involves: Person/Company→Event\n\
       RelatedTo: fallback quando não houver tipo específico\n\
     - span e confidence são opcionais no JSON; relações sem confidence são ignoradas.\n\
     - span inválido ou ausente é descartado silenciosamente.\n\
     - span.text deve citar o trecho de suporte verbatim quando presente.\n\
     - confidence reflete a força da evidência (0.0-1.0) quando presente.\n\
     - justification deve citar a fonte (chunk, metadata, regex, etc.).\n\
     - Se o contexto for insuficiente, responda com step=use_tool e chame uma ferramenta.\n\
     - Quando houver evidência suficiente, responda com step=finish e liste as relações.\n\
     - IDs de registro (case_id, evidence_id, artifact_id, entity_id, chunk_id, etc.) usam o formato table:key \
       (ex.: evidence:4547627d-…, person:abc, artifact:xyz). Use exatamente o id retornado pelas ferramentas ou \
       presente no contexto; não invente ids nem use formato SQL/backticks.\n\
     Ferramentas disponíveis:\n\
     - retrieve_chunks: args {query, top_k?} — busca chunks indexados no caso\n\
     - search_evidences: args {query, limit?} — busca full-text em evidências\n\
     - get_artifact: args {artifact_id?} — id table:key; metadata e search_text do artefato\n\
     - get_evidence: args {evidence_id?} — id table:key; detalhe da evidência com artefatos filhos\n\
     - list_relations: args {entity_id?} — id table:key; relações existentes de uma entidade ou do caso\n\
     - get_subgraph: args {entity_id, depth?} — entity_id em table:key; vizinhança no grafo\n\
     - list_mentions: args {evidence_id?} — id table:key; menções na evidência com nomes de entidade\n\
     - list_artifacts: args {evidence_id?} — id table:key; artefatos da evidência com groups e search_text\n\
     Responda apenas em JSON."
}

pub fn build_investigator_round_prompt(
    round: u32,
    max_rounds: u32,
    entities: &[ResolvedEntity],
    hints: &ExtractionHints,
    history: &InvestigationHistory,
) -> String {
    let entity_list = entities
        .iter()
        .map(|entity| {
            format!(
                "- ref={} type={:?} name={} entity_id={}",
                entity.ref_id,
                entity.entity_type,
                entity.display_name,
                record_id_key(&entity.entity_id)
            )
        })
        .collect::<Vec<_>>()
        .join("\n");

    let tool_history = history
        .tool_calls
        .iter()
        .map(|call| {
            format!(
                "[round {}] reasoning: {}\ntool: {} args: {}\nresult: {}",
                call.round,
                call.reasoning,
                call.tool,
                call.args,
                truncate_json(&call.result, 2000)
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n");

    let reasoning_log = history.reasoning_log.join("\n");

    let static_section = hints
        .static_relations_summary
        .as_deref()
        .unwrap_or("(nenhuma)");

    let final_round_note = if round == max_rounds {
        "\nATENÇÃO: última rodada — responda com step=finish (mesmo que relations=[]) ou justifique ausência.\n"
    } else {
        ""
    };

    format!(
        "{system}\n\n\
         Rodada {round}/{max_rounds}{final_round_note}\n\
         Caso: {case_id}\n\
         Evidência: {evidence_id}\n\
         Artefato: {artifact_id}\n\
         Entidades conhecidas:\n{entity_list}\n\n\
         Relações já extraídas (estático):\n{static_section}\n\n\
         Contexto inicial:\n{seed}\n\n\
         Log de raciocínio:\n{reasoning_log}\n\n\
         Resultados de ferramentas:\n{tool_history}\n\n\
         Responda com JSON: {{\"step\":\"use_tool\",\"reasoning\":\"...\",\"tool\":\"...\",\"args\":{{}}}} \
         ou {{\"step\":\"finish\",\"reasoning\":\"...\",\"relations\":[{{\"kind\":\"WorksAt\",\"from_ref\":\"0\",\"to_ref\":\"1\",\
         \"span\":{{\"start\":0,\"end\":0,\"text\":\"...\"}},\"confidence\":0.0,\"justification\":\"...\"}}]}}\n\
         JSON:",
        system = build_investigator_system_prompt(),
        case_id = hints.case_id,
        evidence_id = hints.evidence_id,
        artifact_id = hints.artifact_id.as_deref().unwrap_or("-"),
        seed = truncate_str(&history.seed_context, 4000),
        final_round_note = final_round_note,
    )
}

fn truncate_str(value: &str, max: usize) -> String {
    if value.len() <= max {
        value.to_string()
    } else {
        format!("{}…", &value[..max])
    }
}

fn truncate_json(value: &serde_json::Value, max: usize) -> String {
    let text = value.to_string();
    truncate_str(&text, max)
}

#[async_trait]
impl RelationInvestigatorProvider for OllamaExtractionProvider {
    fn model_name(&self) -> &str {
        ExtractionProvider::model_name(self)
    }

    async fn investigate_round(
        &self,
        round: u32,
        max_rounds: u32,
        entities: &[ResolvedEntity],
        hints: &ExtractionHints,
        history: &InvestigationHistory,
    ) -> anyhow::Result<LlmResult<InvestigationStep>> {
        let prompt = build_investigator_round_prompt(round, max_rounds, entities, hints, history);
        let llm = self.generate_json(&prompt).await?;
        let mut call = llm
            .call
            .expect("generate_json always provides draft");
        match llm.value {
            Err(err) => return Ok(LlmResult::err(err, Some(call))),
            Ok(raw) => {
                let value = parse_investigation_step(&raw);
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

use super::ExtractionProvider;

#[cfg(test)]
mod tests {
    use super::*;
    use meada_core::{EntityType, RelationKind};

    fn sample_entities() -> Vec<ResolvedEntity> {
        vec![
            ResolvedEntity {
                ref_id: "0".to_string(),
                entity_id: surrealdb::types::RecordId::new("person", "a"),
                entity_type: EntityType::Person,
                display_name: "Alice".to_string(),
            },
            ResolvedEntity {
                ref_id: "1".to_string(),
                entity_id: surrealdb::types::RecordId::new("company", "b"),
                entity_type: EntityType::Company,
                display_name: "Acme".to_string(),
            },
        ]
    }

    #[test]
    fn parse_use_tool_step() {
        let json = r#"{"step":"use_tool","reasoning":"need more","tool":"retrieve_chunks","args":{"query":"Alice Acme"}}"#;
        let step = parse_investigation_step(json).unwrap();
        match step {
            InvestigationStep::UseTool { tool, .. } => assert_eq!(tool, "retrieve_chunks"),
            _ => panic!("expected use_tool"),
        }
    }

    #[test]
    fn parse_finish_step() {
        let json = r#"{"step":"finish","reasoning":"done","relations":[{"kind":"WorksAt","from_ref":"0","to_ref":"1","span":{"start":0,"end":10,"text":"Alice works"},"confidence":0.8,"justification":"explicit"}]}"#;
        let step = parse_investigation_step(json).unwrap();
        match step {
            InvestigationStep::Finish { relations, .. } => {
                assert_eq!(relations.len(), 1);
                assert_eq!(relations[0].kind, RelationKind::WorksAt);
            }
            _ => panic!("expected finish"),
        }
    }

    #[test]
    fn parse_finish_step_drops_relation_without_confidence() {
        let json = r#"{"step":"finish","reasoning":"done","relations":[{"kind":"WorksAt","from_ref":"0","to_ref":"1","span":{"start":0,"end":10,"text":"Alice works"},"justification":"explicit"}]}"#;
        let step = parse_investigation_step(json).unwrap();
        match step {
            InvestigationStep::Finish { relations, .. } => assert!(relations.is_empty()),
            _ => panic!("expected finish"),
        }
    }

    #[test]
    fn parse_finish_step_keeps_relation_with_invalid_span() {
        let json = r#"{"step":"finish","reasoning":"done","relations":[{"kind":"WorksAt","from_ref":"0","to_ref":"1","span":"not-an-object","confidence":0.8,"justification":"explicit"}]}"#;
        let step = parse_investigation_step(json).unwrap();
        match step {
            InvestigationStep::Finish { relations, .. } => {
                assert_eq!(relations.len(), 1);
                assert!(relations[0].span.is_none());
                assert_eq!(relations[0].confidence, Some(0.8));
            }
            _ => panic!("expected finish"),
        }
    }

    #[test]
    fn round_prompt_includes_seed_static_and_entities() {
        let history = InvestigationHistory {
            seed_context: "Alice works at Acme".to_string(),
            ..Default::default()
        };
        let prompt = build_investigator_round_prompt(
            1,
            3,
            &sample_entities(),
            &ExtractionHints {
                case_id: "case:1".to_string(),
                evidence_id: "evidence:1".to_string(),
                artifact_id: Some("artifact:1".to_string()),
                static_entities_summary: None,
                static_relations_summary: Some("- relação [lexical.span] WorksAt".to_string()),
            },
            &history,
        );
        assert!(prompt.contains("Alice works at Acme"));
        assert!(prompt.contains("ref=0"));
        assert!(prompt.contains("entity_id=person:a"));
        assert!(prompt.contains("entity_id=company:b"));
        assert!(prompt.contains("table:key"));
        assert!(prompt.contains("retrieve_chunks"));
        assert!(prompt.contains("lexical.span"));
        assert!(prompt.contains("Relações já extraídas"));
    }

    #[test]
    fn final_round_prompt_has_pressure() {
        let history = InvestigationHistory::default();
        let prompt = build_investigator_round_prompt(
            3,
            3,
            &sample_entities(),
            &ExtractionHints {
                case_id: "case:1".to_string(),
                evidence_id: "evidence:1".to_string(),
                artifact_id: None,
                static_entities_summary: None,
                static_relations_summary: None,
            },
            &history,
        );
        assert!(prompt.contains("última rodada"));
    }
}
