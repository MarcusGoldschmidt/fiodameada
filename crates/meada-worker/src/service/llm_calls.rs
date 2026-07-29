use meada_core::{
    ChunkHitView, LlmCallContext, LlmCallDraft, LlmCallKind, LlmEntityRef, LlmResult, LlmTraceScope,
    RetrievedChunkHit, RuntimeError, TextSpanView,
};
use meada_db::llm_calls::{build_create_input, persist_llm_call, LlmCallLinks};
use surrealdb::types::RecordId;

use crate::context::WorkerContext;
use crate::util::record_id_to_string;

pub fn chunk_hit_from_retrieved(hit: &RetrievedChunkHit) -> ChunkHitView {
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

pub fn hits_from_retrieved(hits: &[RetrievedChunkHit]) -> Vec<ChunkHitView> {
    hits.iter().map(chunk_hit_from_retrieved).collect()
}

pub async fn record_worker_llm_call(
    ctx: &WorkerContext,
    trace: &mut LlmTraceScope,
    draft: LlmCallDraft,
    kind: LlmCallKind,
    case_id: &RecordId,
    context: LlmCallContext,
    links: LlmCallLinks,
    error: Option<String>,
) -> Result<RecordId, RuntimeError> {
    let input = build_create_input(
        draft,
        kind,
        case_id.clone(),
        context,
        trace,
        links,
        error,
    );
    let call = persist_llm_call(&ctx.db, input, trace)
        .await
        .map_err(|err| RuntimeError::Other {
            message: format!("failed to persist llm call: {err}"),
        })?;
    Ok(call.id)
}

pub async fn record_llm_result<T>(
    ctx: &WorkerContext,
    trace: &mut LlmTraceScope,
    llm_result: LlmResult<T>,
    kind: LlmCallKind,
    case_id: &RecordId,
    context: LlmCallContext,
    links: LlmCallLinks,
    failure_prefix: &str,
) -> Result<(T, Option<RecordId>), RuntimeError> {
    let call_id = if let Some(call) = llm_result.call {
        let error = llm_result.value.as_ref().err().map(|e| e.to_string());
        Some(
            record_worker_llm_call(ctx, trace, call, kind, case_id, context, links, error).await?,
        )
    } else {
        None
    };
    let value = llm_result.value.map_err(|err| RuntimeError::Other {
        message: format!("{failure_prefix}: {err}"),
    })?;
    Ok((value, call_id))
}

pub fn entity_refs_from_resolved(resolved: &[meada_core::ResolvedEntity]) -> Vec<LlmEntityRef> {
    resolved
        .iter()
        .map(|entity| LlmEntityRef {
            ref_id: entity.ref_id.clone(),
            entity_type: entity.entity_type,
            display_name: entity.display_name.clone(),
        })
        .collect()
}
