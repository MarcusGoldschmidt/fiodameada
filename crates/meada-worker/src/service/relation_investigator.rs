use meada_ai::{
    resolve_embedding_provider, resolve_extraction_provider, resolve_relation_investigator,
    retrieve, RelationInvestigatorProvider,
};
use meada_core::{
    ChunkHitView, EntityRecord, ExtractionHints, GraphInvestigatorConfig,
    InvestigationHistory, InvestigationStep, InvestigationTool, InvestigationToolCall,
    ListRelationsFilter, LlmCallContext, LlmCallKind, LlmTraceScope, Person, Company,
    Organization, Document, Location, RagConfig, RelationCandidates, RelationInvestigationView,
    ResolvedEntity, RetrieveMode, RetrieveRequest, RuntimeError, TextSpanView,
};
use meada_db::{artifacts, entities, evidences, llm_calls::LlmCallLinks, search};
use meada_graph::build_subgraph;
use serde_json::{json, Value};
use surrealdb::types::RecordId;

use crate::context::WorkerContext;
use crate::service::llm_calls::{entity_refs_from_resolved, record_llm_result};
use crate::util::{parse_record_id, record_id_to_string};

pub struct RelationInvestigationInput<'a> {
    pub ctx: &'a WorkerContext,
    pub job_id: Option<RecordId>,
    pub case_id: &'a RecordId,
    pub evidence_id: &'a RecordId,
    pub root_evidence_id: Option<&'a RecordId>,
    pub artifact_id: &'a RecordId,
    pub artifact_search_text: Option<&'a str>,
    pub resolved: &'a [ResolvedEntity],
    pub hints: &'a ExtractionHints,
    pub rag_config: &'a RagConfig,
    pub investigator_config: &'a GraphInvestigatorConfig,
    pub static_summary: Option<&'a str>,
}

pub struct RelationInvestigationResult {
    pub candidates: RelationCandidates,
    pub view: Option<RelationInvestigationView>,
    pub trace_id: Option<String>,
    pub root_call_id: Option<String>,
}

pub async fn investigate_relations(
    input: RelationInvestigationInput<'_>,
    investigator: &dyn RelationInvestigatorProvider,
) -> Result<RelationInvestigationResult, RuntimeError> {
    let seed_context = build_seed_context(&input).await?;
    let enriched_seed = enrich_seed_context(&seed_context, input.static_summary, input.resolved);
    let mut history = InvestigationHistory {
        seed_context: enriched_seed,
        ..Default::default()
    };
    let mut collected_hits = Vec::new();
    let max_rounds = input.investigator_config.max_rounds.max(1);
    let mut trace = LlmTraceScope::new();
    let mut parent_call_id = None;

    for round in 1..=max_rounds {
        let llm_context = LlmCallContext {
            seed_context: Some(history.seed_context.clone()),
            static_relations_summary: input.hints.static_relations_summary.clone(),
            entity_refs: entity_refs_from_resolved(input.resolved),
            ..Default::default()
        };
        let (step, call_id) = record_llm_result(
            input.ctx,
            &mut trace,
            investigator
                .investigate_round(
                    round,
                    max_rounds,
                    input.resolved,
                    input.hints,
                    &history,
                )
                .await?,
            LlmCallKind::InvestigateRound,
            input.case_id,
            llm_context,
            LlmCallLinks {
                round: Some(round),
                parent_call_id: parent_call_id.clone(),
                job_id: input.job_id.clone(),
                artifact_id: Some(input.artifact_id.clone()),
                evidence_id: Some(input.evidence_id.clone()),
                ..Default::default()
            },
            &format!("investigation round {round} failed"),
        )
        .await?;
        if let Some(call_id) = call_id {
            parent_call_id = Some(call_id);
        }

        match step {
            InvestigationStep::UseTool {
                reasoning,
                tool,
                args,
            } => {
                let result = execute_tool(&input, &tool, &args, &mut collected_hits).await?;
                history.push_tool_call(InvestigationToolCall {
                    round,
                    reasoning,
                    tool,
                    args,
                    result,
                });
            }
            InvestigationStep::Finish {
                reasoning,
                relations,
            } => {
                history.push_reasoning(round, &reasoning);
                let view = RelationInvestigationView {
                    rounds: round,
                    model: investigator.model_name().to_string(),
                    reasoning,
                    tool_calls: history.tool_calls.clone(),
                    hits: collected_hits,
                };
                return Ok(RelationInvestigationResult {
                    candidates: RelationCandidates { relations },
                    view: Some(view),
                    trace_id: Some(trace.trace_id.clone()),
                    root_call_id: trace.root_call_id.as_ref().map(record_id_to_string),
                });
            }
        }
    }

    let fallback_text = build_fallback_context(&history);
    let extractor = resolve_extraction_provider(&input.rag_config.graph.extraction);
    let (candidates, _) = record_llm_result(
        input.ctx,
        &mut trace,
        extractor
            .extract_relations(&fallback_text, input.resolved, input.hints)
            .await?,
        LlmCallKind::ExtractRelations,
        input.case_id,
        LlmCallContext {
            seed_context: Some(fallback_text),
            static_relations_summary: input.hints.static_relations_summary.clone(),
            entity_refs: entity_refs_from_resolved(input.resolved),
            ..Default::default()
        },
        LlmCallLinks {
            parent_call_id: parent_call_id.clone(),
            job_id: input.job_id.clone(),
            artifact_id: Some(input.artifact_id.clone()),
            evidence_id: Some(input.evidence_id.clone()),
            ..Default::default()
        },
        "relation extraction fallback failed",
    )
    .await?;

    let view = RelationInvestigationView {
        rounds: max_rounds,
        model: investigator.model_name().to_string(),
        reasoning: history.reasoning_log.join("\n"),
        tool_calls: history.tool_calls.clone(),
        hits: collected_hits,
    };

    Ok(RelationInvestigationResult {
        candidates,
        view: Some(view),
        trace_id: Some(trace.trace_id.clone()),
        root_call_id: trace.root_call_id.as_ref().map(record_id_to_string),
    })
}

fn enrich_seed_context(
    seed: &str,
    static_summary: Option<&str>,
    resolved: &[ResolvedEntity],
) -> String {
    let entity_list = resolved
        .iter()
        .map(|e| format!("- ref={} {:?} {}", e.ref_id, e.entity_type, e.display_name))
        .collect::<Vec<_>>()
        .join("\n");
    let static_section = static_summary.unwrap_or("(nenhuma)");
    format!(
        "{seed}\n\n## Estático\n{static_section}\n\n## Entidades\n{entity_list}"
    )
}

pub async fn build_seed_context(input: &RelationInvestigationInput<'_>) -> Result<String, RuntimeError> {
    let query = input
        .resolved
        .iter()
        .map(|entity| entity.display_name.as_str())
        .collect::<Vec<_>>()
        .join(" ");

    let embedder = resolve_embedding_provider(&input.rag_config.embedding);
    let query_embedding = embedder.embed_one(&query).await.ok();

    let evidence_filter = input
        .root_evidence_id
        .or(Some(input.evidence_id))
        .map(record_id_to_string);

    let retrieved = retrieve(
        &input.ctx.db,
        input.case_id,
        &RetrieveRequest {
            query: query.clone(),
            mode: RetrieveMode::Hybrid,
            top_k: input.investigator_config.top_k,
            filters: meada_core::RetrieveFilters {
                evidence_id: evidence_filter,
                ..Default::default()
            },
        },
        query_embedding.as_deref(),
        input.rag_config.retrieval.bm25_weight,
        input.rag_config.retrieval.vector_weight,
    )
    .await
    .map_err(RuntimeError::from)?;

    let mut parts = retrieved
        .hits
        .iter()
        .map(|hit| hit.chunk.text.as_str())
        .collect::<Vec<_>>();

    if let Some(search_text) = input.artifact_search_text {
        if !search_text.is_empty() {
            parts.push(search_text);
        }
    }

    if parts.is_empty() {
        return Err(RuntimeError::Skipped(meada_core::SkipReason::NotApplicable {
            reason: "no context for relation investigation".to_string(),
        }));
    }

    Ok(parts.join("\n\n"))
}

fn build_fallback_context(history: &InvestigationHistory) -> String {
    let mut parts = vec![history.seed_context.clone()];
    for call in &history.tool_calls {
        parts.push(format!(
            "[tool {}] {}",
            call.tool,
            truncate_json(&call.result, 3000)
        ));
    }
    parts.join("\n\n")
}

async fn execute_tool(
    input: &RelationInvestigationInput<'_>,
    tool_name: &str,
    args: &Value,
    collected_hits: &mut Vec<ChunkHitView>,
) -> Result<Value, RuntimeError> {
    let tool = InvestigationTool::parse(tool_name).ok_or_else(|| RuntimeError::Other {
        message: format!("unknown investigation tool: {tool_name}"),
    })?;

    match tool {
        InvestigationTool::RetrieveChunks => {
            tool_retrieve_chunks(input, args, collected_hits).await
        }
        InvestigationTool::SearchEvidences => tool_search_evidences(input, args).await,
        InvestigationTool::GetArtifact => tool_get_artifact(input, args).await,
        InvestigationTool::GetEvidence => tool_get_evidence(input, args).await,
        InvestigationTool::ListRelations => tool_list_relations(input, args).await,
        InvestigationTool::GetSubgraph => tool_get_subgraph(input, args).await,
        InvestigationTool::ListMentions => tool_list_mentions(input, args).await,
        InvestigationTool::ListArtifacts => tool_list_artifacts(input, args).await,
    }
}

async fn tool_retrieve_chunks(
    input: &RelationInvestigationInput<'_>,
    args: &Value,
    collected_hits: &mut Vec<ChunkHitView>,
) -> Result<Value, RuntimeError> {
    let query = args
        .get("query")
        .and_then(Value::as_str)
        .ok_or_else(|| RuntimeError::Other {
            message: "retrieve_chunks requires args.query".to_string(),
        })?;
    let top_k = args
        .get("top_k")
        .and_then(Value::as_u64)
        .map(|value| value as u32)
        .unwrap_or(input.investigator_config.top_k);

    let embedder = resolve_embedding_provider(&input.rag_config.embedding);
    let query_embedding = embedder.embed_one(query).await.ok();

    let evidence_filter = input
        .root_evidence_id
        .or(Some(input.evidence_id))
        .map(record_id_to_string);

    let retrieved = retrieve(
        &input.ctx.db,
        input.case_id,
        &RetrieveRequest {
            query: query.to_string(),
            mode: RetrieveMode::Hybrid,
            top_k,
            filters: meada_core::RetrieveFilters {
                evidence_id: evidence_filter,
                ..Default::default()
            },
        },
        query_embedding.as_deref(),
        input.rag_config.retrieval.bm25_weight,
        input.rag_config.retrieval.vector_weight,
    )
    .await
    .map_err(RuntimeError::from)?;

    let hits = retrieved
        .hits
        .iter()
        .map(chunk_hit_from_retrieved)
        .collect::<Vec<_>>();
    collected_hits.extend(hits.clone());

    Ok(json!({ "hits": hits }))
}

async fn tool_search_evidences(
    input: &RelationInvestigationInput<'_>,
    args: &Value,
) -> Result<Value, RuntimeError> {
    let query = args
        .get("query")
        .and_then(Value::as_str)
        .ok_or_else(|| RuntimeError::Other {
            message: "search_evidences requires args.query".to_string(),
        })?;
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .map(|value| value as u32)
        .unwrap_or(10);

    let page = search::search_evidences(
        &input.ctx.db,
        input.case_id,
        query,
        limit,
        0,
        Some(input.ctx.storage.as_ref()),
    )
    .await
    .map_err(RuntimeError::from)?;

    let items = page
        .items
        .iter()
        .map(|item| {
            let snippet = item
                .matches
                .first()
                .and_then(|m| m.snippet.clone())
                .unwrap_or_default();
            json!({
                "evidence_id": record_id_to_string(&item.evidence.id),
                "source_key": item.evidence.source_key,
                "snippet": snippet,
                "score": item.score,
            })
        })
        .collect::<Vec<_>>();

    Ok(json!({ "evidences": items }))
}

async fn tool_get_artifact(
    input: &RelationInvestigationInput<'_>,
    args: &Value,
) -> Result<Value, RuntimeError> {
    let default_id = record_id_to_string(input.artifact_id);
    let artifact_id_str = args
        .get("artifact_id")
        .and_then(Value::as_str)
        .unwrap_or(&default_id);

    let artifact_id = parse_record_id(artifact_id_str).map_err(RuntimeError::from)?;
    let artifact = artifacts::get_artifact(&input.ctx.db, &artifact_id)
        .await
        .map_err(RuntimeError::from)?
        .ok_or_else(|| RuntimeError::Other {
            message: format!("artifact not found: {}", record_id_to_string(&artifact_id)),
        })?;

    Ok(json!({
        "artifact_id": record_id_to_string(&artifact.id),
        "evidence_id": record_id_to_string(&artifact.evidence_id),
        "artifact_group": artifact.artifact_group.as_str(),
        "artifact_key": artifact.artifact_key,
        "search_text": artifact.search_text,
    }))
}

async fn tool_get_evidence(
    input: &RelationInvestigationInput<'_>,
    args: &Value,
) -> Result<Value, RuntimeError> {
    let default_id = record_id_to_string(input.evidence_id);
    let evidence_id_str = args
        .get("evidence_id")
        .and_then(Value::as_str)
        .unwrap_or(&default_id);

    let evidence_id = parse_record_id(evidence_id_str).map_err(RuntimeError::from)?;
    let evidence = evidences::get_evidence(&input.ctx.db, &evidence_id)
        .await
        .map_err(RuntimeError::from)?
        .ok_or_else(|| RuntimeError::Other {
            message: format!("evidence not found: {}", record_id_to_string(&evidence_id)),
        })?;

    let child_artifacts = artifacts::list_artifacts_by_evidence(&input.ctx.db, &evidence_id)
        .await
        .map_err(RuntimeError::from)?;

    let artifacts_json = child_artifacts
        .iter()
        .map(|artifact| {
            json!({
                "artifact_id": record_id_to_string(&artifact.id),
                "artifact_group": artifact.artifact_group.as_str(),
                "artifact_key": artifact.artifact_key,
                "search_text": truncate_opt(artifact.search_text.as_deref(), 500),
            })
        })
        .collect::<Vec<_>>();

    Ok(json!({
        "evidence_id": record_id_to_string(&evidence.id),
        "source_key": evidence.source_key,
        "mime_type": evidence.mime_type,
        "search_text": truncate_opt(evidence.search_text.as_deref(), 1000),
        "artifacts": artifacts_json,
    }))
}

async fn tool_list_relations(
    input: &RelationInvestigationInput<'_>,
    args: &Value,
) -> Result<Value, RuntimeError> {
    let relations = if let Some(entity_id) = args.get("entity_id").and_then(Value::as_str) {
        let entity_id = parse_record_id(entity_id).map_err(RuntimeError::from)?;
        entities::list_relations_for_entity(&input.ctx.db, &entity_id)
            .await
            .map_err(RuntimeError::from)?
    } else {
        entities::list_relations_by_case(
            &input.ctx.db,
            input.case_id,
            &ListRelationsFilter::default(),
        )
        .await
        .map_err(RuntimeError::from)?
    };

    let items = relations
        .iter()
        .map(|relation| {
            json!({
                "id": record_id_to_string(&relation.id),
                "kind": relation.kind,
                "from_id": record_id_to_string(&relation.from_id),
                "to_id": record_id_to_string(&relation.to_id),
                "confidence": relation.confidence,
                "justification": relation.justification,
            })
        })
        .collect::<Vec<_>>();

    Ok(json!({ "relations": items }))
}

async fn tool_get_subgraph(
    input: &RelationInvestigationInput<'_>,
    args: &Value,
) -> Result<Value, RuntimeError> {
    let entity_id = args
        .get("entity_id")
        .and_then(Value::as_str)
        .ok_or_else(|| RuntimeError::Other {
            message: "get_subgraph requires args.entity_id".to_string(),
        })?;
    let depth = args
        .get("depth")
        .and_then(Value::as_u64)
        .map(|value| value as u32)
        .unwrap_or(2);

    let entity_id = parse_record_id(entity_id).map_err(RuntimeError::from)?;
    let subgraph = build_subgraph(&input.ctx.db, &entity_id, depth)
        .await
        .map_err(|err| RuntimeError::Other {
            message: format!("get_subgraph failed: {err}"),
        })?;

    Ok(serde_json::to_value(subgraph).unwrap_or_else(|_| json!({ "nodes": [], "edges": [] })))
}

async fn tool_list_mentions(
    input: &RelationInvestigationInput<'_>,
    args: &Value,
) -> Result<Value, RuntimeError> {
    let default_id = record_id_to_string(input.evidence_id);
    let evidence_id_str = args
        .get("evidence_id")
        .and_then(Value::as_str)
        .unwrap_or(&default_id);
    let evidence_id = parse_record_id(evidence_id_str).map_err(RuntimeError::from)?;

    let mentions = entities::list_mentions_by_evidence(&input.ctx.db, &evidence_id)
        .await
        .map_err(RuntimeError::from)?;

    let mut items = Vec::new();
    for mention in &mentions {
        let display_name = mention_entity_name(&input.ctx.db, &mention.entity_id).await?;
        items.push(json!({
            "mention_id": record_id_to_string(&mention.id),
            "entity_id": record_id_to_string(&mention.entity_id),
            "display_name": display_name,
            "span_start": mention.span_start,
            "span_end": mention.span_end,
            "extractor": mention.extractor,
        }));
    }

    Ok(json!({ "mentions": items }))
}

async fn tool_list_artifacts(
    input: &RelationInvestigationInput<'_>,
    args: &Value,
) -> Result<Value, RuntimeError> {
    let default_id = record_id_to_string(input.evidence_id);
    let evidence_id_str = args
        .get("evidence_id")
        .and_then(Value::as_str)
        .unwrap_or(&default_id);
    let evidence_id = parse_record_id(evidence_id_str).map_err(RuntimeError::from)?;

    let artifact_list = artifacts::list_artifacts_by_evidence(&input.ctx.db, &evidence_id)
        .await
        .map_err(RuntimeError::from)?;

    let items = artifact_list
        .iter()
        .map(|artifact| {
            json!({
                "artifact_id": record_id_to_string(&artifact.id),
                "artifact_group": artifact.artifact_group.as_str(),
                "artifact_key": artifact.artifact_key,
                "search_text": truncate_opt(artifact.search_text.as_deref(), 500),
            })
        })
        .collect::<Vec<_>>();

    Ok(json!({ "artifacts": items }))
}

async fn mention_entity_name(
    db: &meada_db::DB,
    entity_id: &RecordId,
) -> Result<String, RuntimeError> {
    let table = entity_id.table.as_str();
    match table {
        "person" => {
            if let Some(entity) = entities::get_entity::<Person>(db, entity_id)
                .await
                .map_err(RuntimeError::from)?
            {
                return Ok(entity.display_name().to_string());
            }
        }
        "company" => {
            if let Some(entity) = entities::get_entity::<Company>(db, entity_id)
                .await
                .map_err(RuntimeError::from)?
            {
                return Ok(entity.display_name().to_string());
            }
        }
        "organization" => {
            if let Some(entity) = entities::get_entity::<Organization>(db, entity_id)
                .await
                .map_err(RuntimeError::from)?
            {
                return Ok(entity.display_name().to_string());
            }
        }
        "document" => {
            if let Some(entity) = entities::get_entity::<Document>(db, entity_id)
                .await
                .map_err(RuntimeError::from)?
            {
                return Ok(entity.display_name().to_string());
            }
        }
        "location" => {
            if let Some(entity) = entities::get_entity::<Location>(db, entity_id)
                .await
                .map_err(RuntimeError::from)?
            {
                return Ok(entity.display_name().to_string());
            }
        }
        _ => {}
    }
    Ok(record_id_to_string(entity_id))
}

fn chunk_hit_from_retrieved(hit: &meada_core::RetrievedChunkHit) -> ChunkHitView {
    ChunkHitView {
        score: hit.score,
        text: hit.chunk.text.clone(),
        chunk_id: record_id_to_string(&hit.chunk.id),
        evidence_id: record_id_to_string(&hit.chunk.evidence_id),
        artifact_id: hit
            .chunk
            .artifact_id
            .as_ref()
            .map(record_id_to_string),
        source_key: hit.source_key.clone().unwrap_or_default(),
        span: TextSpanView {
            start: hit.chunk.span_start,
            end: hit.chunk.span_end,
            text: hit.chunk.text.clone(),
        },
    }
}

fn truncate_json(value: &Value, max: usize) -> String {
    let text = value.to_string();
    if text.len() <= max {
        text
    } else {
        format!("{}…", &text[..max])
    }
}

fn truncate_opt(value: Option<&str>, max: usize) -> Option<String> {
    value.map(|text| {
        if text.len() <= max {
            text.to_string()
        } else {
            format!("{}…", &text[..max])
        }
    })
}

pub fn should_use_investigator(rag_config: &RagConfig) -> bool {
    rag_config.graph.extraction.investigator.enabled
        && resolve_relation_investigator(&rag_config.graph.extraction).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use meada_core::EntityType;

    #[test]
    fn should_use_investigator_when_ollama_enabled() {
        let mut config = RagConfig::default();
        config.graph.extraction.provider = "ollama".to_string();
        config.graph.extraction.investigator.enabled = true;
        assert!(should_use_investigator(&config));
    }

    #[test]
    fn should_use_investigator_when_mock_enabled() {
        let mut config = RagConfig::default();
        config.graph.extraction.provider = "mock".to_string();
        config.graph.extraction.investigator.enabled = true;
        assert!(should_use_investigator(&config));
    }

    #[test]
    fn should_not_use_investigator_when_disabled() {
        let mut config = RagConfig::default();
        config.graph.extraction.investigator.enabled = false;
        assert!(!should_use_investigator(&config));
    }

    #[test]
    fn enrich_seed_includes_static_and_entities() {
        let resolved = vec![ResolvedEntity {
            ref_id: "0".to_string(),
            entity_id: surrealdb::types::RecordId::new("person", "a"),
            entity_type: EntityType::Person,
            display_name: "Alice".to_string(),
        }];
        let enriched = enrich_seed_context("seed text", Some("- relação static"), &resolved);
        assert!(enriched.contains("## Estático"));
        assert!(enriched.contains("Alice"));
    }
}
