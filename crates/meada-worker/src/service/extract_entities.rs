use meada_bus::Message;
use meada_core::{
    CreateMentionInput, ExtractEntitiesPayload, ExtractionHints, FatalReason, LlmCallContext,
    LlmCallKind, LlmTraceScope, RetrieveMode, RetrieveRequest, RuntimeError, SkipReason,
};
use meada_db::{artifacts, entities, evidences};
use meada_db::llm_calls::LlmCallLinks;
use meada_graph::resolve_entity;
use meada_telemetry::record_job_processed;
use meada_ai::{
    extract_static_entities, format_static_entity_summary, resolve_embedding_provider,
    resolve_extraction_provider, retrieve, StaticArtifactView, StaticEntityInput,
    StaticEvidenceView,
};
use std::time::Instant;
use surrealdb::types::RecordId;
use tracing::Instrument;

use crate::context::WorkerContext;
use crate::service::extract_relations::enqueue_extract_relations;
use crate::service::llm_calls::{hits_from_retrieved, record_llm_result};
use crate::service::rag_config::get_rag_config;
use crate::util::{job_status, parse_record_id, record_id_to_string};

pub async fn handle_extract_entities(
    ctx: &WorkerContext,
    job_id: Option<RecordId>,
    payload: ExtractEntitiesPayload,
) -> Result<(), RuntimeError> {
    let started = Instant::now();
    let span = tracing::info_span!(
        "handle_extract_entities",
        job.kind = "extract_entities",
        job.id = ?job_id,
        case_id = %payload.case_id,
        artifact_id = %payload.artifact_id,
    );
    let result = handle_extract_entities_inner(ctx, job_id.clone(), payload)
        .instrument(span)
        .await;
    record_job_processed(
        "extract_entities",
        job_status(&result),
        started.elapsed().as_millis() as u64,
    );
    result
}

#[tracing::instrument(skip(ctx, payload))]
async fn handle_extract_entities_inner(
    ctx: &WorkerContext,
    job_id: Option<RecordId>,
    payload: ExtractEntitiesPayload,
) -> Result<(), RuntimeError> {
    let case_id = parse_record_id(&payload.case_id).map_err(RuntimeError::from)?;
    let artifact_id = parse_record_id(&payload.artifact_id).map_err(RuntimeError::from)?;

    let rag_config = get_rag_config(ctx, &case_id).await?;
    if !rag_config.enabled || !rag_config.graph.enabled {
        return Err(RuntimeError::Skipped(SkipReason::NotApplicable {
            reason: "graph rag is disabled".to_string(),
        }));
    }

    let artifact = artifacts::get_artifact(&ctx.db, &artifact_id)
        .await
        .map_err(RuntimeError::from)?
        .ok_or_else(|| {
            RuntimeError::Fatal(FatalReason::NotFound {
                resource: "artifact".to_string(),
            })
        })?;

    if artifact.case_id != case_id {
        return Err(RuntimeError::Fatal(FatalReason::InvalidConfig {
            field: "case_id".to_string(),
            message: "artifact does not belong to case".to_string(),
        }));
    }

    let evidence = evidences::get_evidence(&ctx.db, &artifact.evidence_id)
        .await
        .map_err(RuntimeError::from)?
        .ok_or_else(|| {
            RuntimeError::Fatal(FatalReason::NotFound {
                resource: "evidence".to_string(),
            })
        })?;

    let sibling_artifacts =
        artifacts::list_artifacts_by_evidence(&ctx.db, &artifact.evidence_id)
            .await
            .map_err(RuntimeError::from)?;

    let mut static_summary = String::new();

    if rag_config.graph.extraction.static_enabled {
        let static_output = build_static_entity_output(&evidence, &artifact, &sibling_artifacts);
        static_summary = format_static_entity_summary(&static_output);
        persist_static_entities(
            ctx,
            &case_id,
            &artifact_id,
            &artifact.evidence_id,
            static_output,
        )
        .await?;
    }

    let provider = rag_config.graph.extraction.provider.as_str();
    if provider == "ollama" || provider == "mock" {
        run_llm_entity_extraction(
            ctx,
            job_id,
            &case_id,
            &artifact_id,
            &artifact,
            &rag_config,
            &static_summary,
        )
        .await?;
    }

    let mentions = entities::list_mentions_by_evidence(&ctx.db, &artifact.evidence_id)
        .await
        .map_err(RuntimeError::from)?;

    if mentions.len() < 2 {
        return Err(RuntimeError::Skipped(SkipReason::NotApplicable {
            reason: "not enough mentions for relation extraction".to_string(),
        }));
    }

    enqueue_extract_relations(ctx, &case_id, &artifact_id).await?;
    Ok(())
}

fn build_static_entity_output(
    evidence: &meada_core::Evidence,
    artifact: &meada_core::Artifact,
    sibling_artifacts: &[meada_core::Artifact],
) -> meada_ai::StaticEntityOutput {
    let evidence_view = StaticEvidenceView {
        source_key: evidence.source_key.clone(),
        properties: evidence.properties.clone(),
        search_text: evidence.search_text.clone(),
    };
    let artifact_view = StaticArtifactView {
        artifact_group: artifact.artifact_group.as_str().to_string(),
        value: artifact.value.0.clone(),
        search_text: artifact.search_text.clone(),
    };
    let siblings: Vec<StaticArtifactView> = sibling_artifacts
        .iter()
        .filter(|item| item.id != artifact.id)
        .map(|item| StaticArtifactView {
            artifact_group: item.artifact_group.as_str().to_string(),
            value: item.value.0.clone(),
            search_text: item.search_text.clone(),
        })
        .collect();

    let input = StaticEntityInput {
        evidence: &evidence_view,
        artifact: &artifact_view,
        sibling_artifacts: &siblings,
    };

    extract_static_entities(&input)
}

async fn persist_static_entities(
    ctx: &WorkerContext,
    case_id: &RecordId,
    artifact_id: &RecordId,
    evidence_id: &RecordId,
    output: meada_ai::StaticEntityOutput,
) -> Result<(), RuntimeError> {
    for draft in output.entities {
        let entity_id = resolve_entity(&ctx.db, case_id, &draft.candidate)
            .await
            .map_err(RuntimeError::from)?;

        if entities::mention_exists(
            &ctx.db,
            case_id,
            evidence_id,
            Some(artifact_id),
            draft.candidate.span.as_ref().map(|span| span.text.as_str()),
            &entity_id,
        )
        .await
        .map_err(RuntimeError::from)?
        {
            continue;
        }

        entities::create_mention(
            &ctx.db,
            CreateMentionInput {
                case_id: case_id.clone(),
                entity_id,
                evidence_id: Some(evidence_id.clone()),
                artifact_id: Some(artifact_id.clone()),
                span: draft.candidate.span,
                confidence: draft.candidate.confidence,
                extractor: "static".to_string(),
            },
        )
        .await
        .map_err(RuntimeError::from)?;
    }
    Ok(())
}

async fn run_llm_entity_extraction(
    ctx: &WorkerContext,
    job_id: Option<RecordId>,
    case_id: &RecordId,
    artifact_id: &RecordId,
    artifact: &meada_core::Artifact,
    rag_config: &meada_core::RagConfig,
    static_summary: &str,
) -> Result<(), RuntimeError> {
    let query = artifact
        .search_text
        .as_deref()
        .unwrap_or("entidades")
        .chars()
        .take(120)
        .collect::<String>();

    let embedder = resolve_embedding_provider(&rag_config.embedding);
    let query_embedding = embedder.embed_one(&query).await.ok();

    let evidence_filter = artifact
        .root_evidence_id
        .as_ref()
        .or(Some(&artifact.evidence_id))
        .map(record_id_to_string);

    let retrieved = retrieve(
        &ctx.db,
        case_id,
        &RetrieveRequest {
            query: query.clone(),
            mode: RetrieveMode::Hybrid,
            top_k: rag_config.graph.extraction.investigator.top_k,
            filters: meada_core::RetrieveFilters {
                evidence_id: evidence_filter,
                ..Default::default()
            },
        },
        query_embedding.as_deref(),
        rag_config.retrieval.bm25_weight,
        rag_config.retrieval.vector_weight,
    )
    .await
    .map_err(RuntimeError::from)?;

    if retrieved.hits.is_empty() && artifact.search_text.is_none() {
        return Ok(());
    }

    let mut context_text = retrieved
        .hits
        .iter()
        .map(|hit| hit.chunk.text.as_str())
        .collect::<Vec<_>>()
        .join("\n\n");
    if let Some(search_text) = artifact.search_text.as_deref() {
        if !context_text.is_empty() {
            context_text.push_str("\n\n");
        }
        context_text.push_str(search_text);
    }

    let extractor = resolve_extraction_provider(&rag_config.graph.extraction);
    let hints = ExtractionHints {
        case_id: record_id_to_string(case_id),
        evidence_id: record_id_to_string(&artifact.evidence_id),
        artifact_id: Some(record_id_to_string(artifact_id)),
        static_entities_summary: if static_summary.is_empty() {
            None
        } else {
            Some(static_summary.to_string())
        },
        static_relations_summary: None,
    };

    let mut trace = LlmTraceScope::new();
    let llm_context = LlmCallContext {
        query: Some(query),
        hits: hits_from_retrieved(&retrieved.hits),
        static_entities_summary: hints.static_entities_summary.clone(),
        ..Default::default()
    };
    let (candidates, _) = record_llm_result(
        ctx,
        &mut trace,
        extractor.extract_entities(&context_text, &hints).await?,
        LlmCallKind::ExtractEntities,
        case_id,
        llm_context,
        LlmCallLinks {
            job_id: job_id.clone(),
            artifact_id: Some(artifact_id.clone()),
            evidence_id: Some(artifact.evidence_id.clone()),
            ..Default::default()
        },
        "entity extraction failed",
    )
    .await?;

    for candidate in candidates.entities {
        if candidate.confidence.is_none() {
            continue;
        }

        let entity_id = resolve_entity(&ctx.db, case_id, &candidate)
            .await
            .map_err(RuntimeError::from)?;

        if entities::mention_exists(
            &ctx.db,
            case_id,
            &artifact.evidence_id,
            Some(artifact_id),
            candidate.span.as_ref().map(|span| span.text.as_str()),
            &entity_id,
        )
        .await
        .map_err(RuntimeError::from)?
        {
            continue;
        }

        entities::create_mention(
            &ctx.db,
            CreateMentionInput {
                case_id: case_id.clone(),
                entity_id,
                evidence_id: Some(artifact.evidence_id.clone()),
                artifact_id: Some(artifact_id.clone()),
                span: candidate.span,
                confidence: candidate.confidence,
                extractor: "llm".to_string(),
            },
        )
        .await
        .map_err(RuntimeError::from)?;
    }

    Ok(())
}

#[tracing::instrument(skip(ctx), fields(case_id = %record_id_to_string(case_id), artifact_id = %record_id_to_string(artifact_id)))]
pub(crate) async fn enqueue_extract_entities(
    ctx: &WorkerContext,
    case_id: &RecordId,
    artifact_id: &RecordId,
) -> Result<(), RuntimeError> {
    use meada_core::{EnqueueJobInput, ExtractEntitiesPayload};
    use meada_db::jobs;
    use serde_json::json;

    let payload = ExtractEntitiesPayload {
        case_id: record_id_to_string(case_id),
        artifact_id: record_id_to_string(artifact_id),
    };

    jobs::enqueue_job(
        &ctx.db,
        EnqueueJobInput {
            case_id: case_id.clone(),
            kind: crate::messages::ExtractEntitiesMessage::topic().to_string(),
            topic: crate::messages::ExtractEntitiesMessage::topic().to_string(),
            payload: json!(payload),
            max_attempts: ctx.config.default_max_attempts,
        },
    )
    .await
    .map_err(RuntimeError::from)?;

    Ok(())
}
