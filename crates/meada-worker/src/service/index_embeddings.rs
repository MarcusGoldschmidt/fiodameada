use meada_core::{
    CreateChunkInput, FatalReason, IndexEmbeddingsPayload, RuntimeError, SkipReason,
    UpsertChunksInput,
};
use meada_bus::Message;
use meada_db::{artifacts, chunks, evidences};
use meada_telemetry::record_job_processed;
use meada_ai::{TokenChunker, chunk_sources, resolve_embedding_provider, resolve_indexable_sources};
use std::time::Instant;
use surrealdb::types::RecordId;
use tracing::Instrument;

use crate::context::WorkerContext;
use crate::service::rag_config::get_rag_config;
use crate::util::{job_status, parse_record_id, record_id_to_string};

pub async fn handle_index_embeddings(
    ctx: &WorkerContext,
    job_id: Option<RecordId>,
    payload: IndexEmbeddingsPayload,
) -> Result<(), RuntimeError> {
    let started = Instant::now();
    let span = tracing::info_span!(
        "handle_index_embeddings",
        job.kind = "index_embeddings",
        job.id = ?job_id,
        case_id = %payload.case_id,
        evidence_id = %payload.evidence_id,
    );
    let result = handle_index_embeddings_inner(ctx, payload)
        .instrument(span)
        .await;
    record_job_processed(
        "index_embeddings",
        job_status(&result),
        started.elapsed().as_millis() as u64,
    );
    result
}

#[tracing::instrument(skip(ctx, payload))]
async fn handle_index_embeddings_inner(
    ctx: &WorkerContext,
    payload: IndexEmbeddingsPayload,
) -> Result<(), RuntimeError> {
    let case_id = parse_record_id(&payload.case_id).map_err(RuntimeError::from)?;
    let evidence_id = parse_record_id(&payload.evidence_id).map_err(RuntimeError::from)?;
    let artifact_filter = payload
        .artifact_id
        .as_deref()
        .map(parse_record_id)
        .transpose()
        .map_err(RuntimeError::from)?;

    let rag_config = get_rag_config(ctx, &case_id).await?;
    if !rag_config.enabled {
        return Err(RuntimeError::Skipped(SkipReason::NotApplicable {
            reason: "rag is disabled".to_string(),
        }));
    }

    let evidence = evidences::get_evidence(&ctx.db, &evidence_id)
        .await
        .map_err(RuntimeError::from)?
        .ok_or_else(|| {
            RuntimeError::Fatal(FatalReason::NotFound {
                resource: "evidence".to_string(),
            })
        })?;

    if evidence.case_id != case_id {
        return Err(RuntimeError::Fatal(FatalReason::InvalidConfig {
            field: "case_id".to_string(),
            message: "evidence does not belong to case".to_string(),
        }));
    }

    let artifacts = artifacts::list_artifacts_by_evidence(&ctx.db, &evidence_id)
        .await
        .map_err(RuntimeError::from)?;

    let blob_bytes = load_evidence_bytes(ctx, &evidence).await?;
    let body_text = blob_bytes.as_ref().and_then(|bytes| {
        meada_core::extract_indexable_body_text(
            evidence.mime_type.as_deref(),
            &evidence.properties,
            bytes,
        )
    });

    let sources = resolve_indexable_sources(
        &evidence,
        &artifacts,
        body_text.as_deref(),
        blob_bytes.as_deref(),
        artifact_filter.as_ref(),
    );

    if sources.is_empty() {
        return Err(RuntimeError::Skipped(SkipReason::NotApplicable {
            reason: "no indexable text".to_string(),
        }));
    }

    let chunker = TokenChunker::new(&rag_config.chunking);
    let grouped = chunk_sources(&sources, &chunker);

    let mut by_artifact: std::collections::HashMap<
        Option<RecordId>,
        Vec<(meada_ai::IndexableSource, meada_ai::ChunkOutput)>,
    > = std::collections::HashMap::new();

    for (source, chunk) in grouped {
        by_artifact
            .entry(source.artifact_id.clone())
            .or_default()
            .push((source, chunk));
    }

    let embedder = resolve_embedding_provider(&rag_config.embedding);

    for (artifact_id, entries) in by_artifact {
        let mut create_inputs = Vec::with_capacity(entries.len());
        let mut keep_hashes = Vec::with_capacity(entries.len());

        for (source, chunk) in entries {
            keep_hashes.push(chunk.content_hash.clone());
            let mut embedding = None;
            let mut embedding_model = None;

            if rag_config.embedding.provider != "disabled" {
                match embedder.embed_one(&chunk.text).await {
                    Ok(vector) => {
                        embedding = Some(vector);
                        embedding_model = Some(embedder.model_name().to_string());
                    }
                    Err(err) => {
                        tracing::warn!(error = %err, "failed to embed chunk; storing without embedding");
                    }
                }
            }

            create_inputs.push(CreateChunkInput {
                case_id: case_id.clone(),
                evidence_id: evidence_id.clone(),
                artifact_id: artifact_id.clone(),
                chunk_index: chunk.chunk_index,
                text: chunk.text,
                span_start: chunk.span_start,
                span_end: chunk.span_end,
                source_kind: source.source_kind,
                content_hash: chunk.content_hash,
                embedding,
                embedding_model,
            });
        }

        chunks::upsert_chunks(
            &ctx.db,
            UpsertChunksInput {
                case_id: case_id.clone(),
                evidence_id: evidence_id.clone(),
                artifact_id: artifact_id.clone(),
                chunks: create_inputs,
            },
        )
        .await
        .map_err(RuntimeError::from)?;

        chunks::delete_stale_chunks(
            &ctx.db,
            &case_id,
            &evidence_id,
            artifact_id.as_ref(),
            &keep_hashes,
        )
        .await
        .map_err(RuntimeError::from)?;

        if rag_config.graph.enabled {
            if let Some(ref art_id) = artifact_id {
                crate::service::extract_entities::enqueue_extract_entities(
                    ctx,
                    &case_id,
                    art_id,
                )
                .await?;
            }
        }
    }

    Ok(())
}

async fn load_evidence_bytes(
    ctx: &WorkerContext,
    evidence: &meada_core::Evidence,
) -> Result<Option<Vec<u8>>, RuntimeError> {
    if let Some(storage_key) = evidence.storage_key.as_ref() {
        let bytes = ctx
            .storage
            .get(storage_key)
            .await
            .map_err(|err| meada_core::RuntimeError::Retryable(meada_core::RetryableReason::TempIo {
                message: format!("read evidence blob: {err}"),
            }))?;
        return Ok(Some(bytes));
    }

    if let Some(path) = evidence.local_path.as_ref() {
        let bytes = tokio::fs::read(path).await.map_err(|err| {
            meada_core::RuntimeError::Retryable(meada_core::RetryableReason::TempIo {
                message: format!("read evidence local path: {err}"),
            })
        })?;
        return Ok(Some(bytes));
    }

    Ok(None)
}

#[tracing::instrument(skip(ctx), fields(case_id = %record_id_to_string(case_id), evidence_id = %record_id_to_string(evidence_id)))]
pub(crate) async fn enqueue_index_embeddings(
    ctx: &WorkerContext,
    case_id: &RecordId,
    evidence_id: &RecordId,
    artifact_id: Option<&RecordId>,
) -> Result<(), RuntimeError> {
    use meada_core::{EnqueueJobInput, IndexEmbeddingsPayload};
    use meada_db::jobs;
    use serde_json::json;

    let payload = IndexEmbeddingsPayload {
        case_id: record_id_to_string(case_id),
        evidence_id: record_id_to_string(evidence_id),
        artifact_id: artifact_id.map(record_id_to_string),
    };

    jobs::enqueue_job(
        &ctx.db,
        EnqueueJobInput {
            case_id: case_id.clone(),
            kind: crate::messages::IndexEmbeddingsMessage::topic().to_string(),
            topic: crate::messages::IndexEmbeddingsMessage::topic().to_string(),
            payload: json!(payload),
            max_attempts: ctx.config.default_max_attempts,
        },
    )
    .await
    .map_err(RuntimeError::from)?;

    Ok(())
}

pub fn is_indexable_artifact(value: &meada_core::ArtifactValue) -> bool {
    matches!(
        value,
        meada_core::ArtifactValue::OfficeDocument { .. }
            | meada_core::ArtifactValue::SpreadsheetDocument { .. }
            | meada_core::ArtifactValue::HtmlDocument { .. }
    )
}

pub fn should_index_evidence_mime(mime: Option<&str>) -> bool {
    mime.is_some_and(meada_core::is_text_mime)
}
