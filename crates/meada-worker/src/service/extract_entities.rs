use meada_bus::Message;
use meada_core::{
    CreateMentionInput, ExtractEntitiesPayload, ExtractionHints, FatalReason, RetrieveMode,
    RetrieveRequest, RuntimeError, SkipReason,
};
use meada_db::{artifacts, entities};
use meada_graph::resolve_entity;
use meada_telemetry::record_job_processed;
use meada_ai::{resolve_embedding_provider, resolve_extraction_provider, retrieve};
use std::time::Instant;
use surrealdb::types::RecordId;
use tracing::Instrument;

use crate::context::WorkerContext;
use crate::service::extract_relations::enqueue_extract_relations;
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
    let result = handle_extract_entities_inner(ctx, payload)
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

    let query = artifact
        .search_text
        .as_deref()
        .unwrap_or("entity")
        .chars()
        .take(120)
        .collect::<String>();

    let embedder = resolve_embedding_provider(&rag_config.embedding);
    let query_embedding = embedder.embed_one(&query).await.ok();

    let retrieved = retrieve(
        &ctx.db,
        &case_id,
        &RetrieveRequest {
            query: query.clone(),
            mode: RetrieveMode::Hybrid,
            top_k: 5,
            filters: meada_core::RetrieveFilters {
                evidence_id: Some(record_id_to_string(&artifact.evidence_id)),
                ..Default::default()
            },
        },
        query_embedding.as_deref(),
        rag_config.retrieval.bm25_weight,
        rag_config.retrieval.vector_weight,
    )
    .await
    .map_err(RuntimeError::from)?;

    if retrieved.hits.is_empty() {
        return Err(RuntimeError::Skipped(SkipReason::NotApplicable {
            reason: "no retrieved chunks for entity extraction".to_string(),
        }));
    }

    let mut context_text = retrieved
        .hits
        .iter()
        .map(|hit| hit.chunk.text.as_str())
        .collect::<Vec<_>>()
        .join("\n\n");
    if let Some(search_text) = artifact.search_text.as_deref() {
        context_text.push_str("\n\n");
        context_text.push_str(search_text);
    }

    let extractor = resolve_extraction_provider(&rag_config.graph.extraction);
    let hints = ExtractionHints {
        case_id: record_id_to_string(&case_id),
        evidence_id: record_id_to_string(&artifact.evidence_id),
        artifact_id: Some(record_id_to_string(&artifact_id)),
    };

    let candidates = extractor
        .extract_entities(&context_text, &hints)
        .await
        .map_err(|err| RuntimeError::Other {
            message: format!("entity extraction failed: {err}"),
        })?;

    if candidates.entities.is_empty() {
        return Err(RuntimeError::Skipped(SkipReason::NotApplicable {
            reason: "no entities extracted from retrieved chunks".to_string(),
        }));
    }

    let mut created_mentions = 0u32;
    for candidate in candidates.entities {
        let entity_id = resolve_entity(&ctx.db, &case_id, &candidate)
            .await
            .map_err(RuntimeError::from)?;

        if entities::mention_exists(
            &ctx.db,
            &case_id,
            &artifact.evidence_id,
            Some(&artifact_id),
            &candidate.span.text,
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
        created_mentions += 1;
    }

    if created_mentions == 0 {
        return Err(RuntimeError::Skipped(SkipReason::NotApplicable {
            reason: "all extracted entities already mentioned".to_string(),
        }));
    }

    enqueue_extract_relations(ctx, &case_id, &artifact_id).await?;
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
