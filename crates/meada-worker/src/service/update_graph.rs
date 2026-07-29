use meada_bus::Message;
use meada_core::{RuntimeError, SkipReason, UpdateGraphPayload, UpsertGraphCommunityInput, LlmCallContext, LlmCallKind, LlmTraceScope};
use meada_db::{graph_communities, llm_calls::LlmCallLinks};
use meada_graph::{detect_communities, summarize_community};
use meada_telemetry::record_job_processed;
use meada_ai::{resolve_embedding_provider, resolve_generation_provider};
use std::time::Instant;
use surrealdb::types::RecordId;
use tracing::Instrument;

use crate::context::WorkerContext;
use crate::service::llm_calls::record_worker_llm_call;
use crate::service::rag_config::get_rag_config;
use crate::util::{job_status, parse_record_id, record_id_to_string};

pub async fn handle_update_graph(
    ctx: &WorkerContext,
    job_id: Option<RecordId>,
    payload: UpdateGraphPayload,
) -> Result<(), RuntimeError> {
    let started = Instant::now();
    let span = tracing::info_span!(
        "handle_update_graph",
        job.kind = "update_graph",
        job.id = ?job_id,
        case_id = %payload.case_id,
    );
    let result = handle_update_graph_inner(ctx, job_id.clone(), payload)
        .instrument(span)
        .await;
    record_job_processed(
        "update_graph",
        job_status(&result),
        started.elapsed().as_millis() as u64,
    );
    result
}

#[tracing::instrument(skip(ctx, payload))]
async fn handle_update_graph_inner(
    ctx: &WorkerContext,
    job_id: Option<RecordId>,
    payload: UpdateGraphPayload,
) -> Result<(), RuntimeError> {
    let case_id = parse_record_id(&payload.case_id).map_err(RuntimeError::from)?;

    let rag_config = get_rag_config(ctx, &case_id).await?;
    if !rag_config.enabled || !rag_config.graph.enabled {
        return Err(RuntimeError::Skipped(SkipReason::NotApplicable {
            reason: "graph rag is disabled".to_string(),
        }));
    }

    graph_communities::delete_graph_communities_by_case(&ctx.db, &case_id)
        .await
        .map_err(RuntimeError::from)?;

    let communities = detect_communities(
        &ctx.db,
        &case_id,
        rag_config.graph.communities.min_size,
    )
    .await
    .map_err(RuntimeError::from)?;

    if communities.is_empty() {
        return Err(RuntimeError::Skipped(SkipReason::NotApplicable {
            reason: "no graph communities detected".to_string(),
        }));
    }

    let generator = resolve_generation_provider(&rag_config.generation);
    let embedder = resolve_embedding_provider(&rag_config.embedding);

    for community in communities {
        let summary_result = summarize_community(
            &ctx.db,
            &case_id,
            &community,
            &rag_config.graph.communities,
            generator.as_ref(),
        )
        .await
        .map_err(RuntimeError::from)?;

        let summary_embedding = embedder
            .embed_one(&summary_result.summary)
            .await
            .ok();

        let community_record = graph_communities::upsert_graph_community(
            &ctx.db,
            UpsertGraphCommunityInput {
                case_id: case_id.clone(),
                label: community.label.clone(),
                entity_ids: community.entity_ids.clone(),
                relation_ids: community.relation_ids.clone(),
                summary: summary_result.summary.clone(),
                summary_embedding,
                member_count: community.entity_ids.len() as i64,
                metadata: serde_json::json!({}),
            },
        )
        .await
        .map_err(RuntimeError::from)?;

        let mut trace = LlmTraceScope::new();
        let _ = record_worker_llm_call(
            ctx,
            &mut trace,
            summary_result.call,
            LlmCallKind::CommunitySummary,
            &case_id,
            LlmCallContext {
                seed_context: Some(summary_result.prompt),
                ..Default::default()
            },
            LlmCallLinks {
                job_id: job_id.clone(),
                community_id: Some(community_record.id.clone()),
                ..Default::default()
            },
            None,
        )
        .await?;
    }

    Ok(())
}

#[tracing::instrument(skip(ctx), fields(case_id = %record_id_to_string(case_id)))]
pub(crate) async fn enqueue_update_graph(
    ctx: &WorkerContext,
    case_id: &RecordId,
    relation_ids: Vec<String>,
) -> Result<(), RuntimeError> {
    use meada_core::{EnqueueJobInput, UpdateGraphPayload};
    use meada_db::jobs;
    use serde_json::json;

    let payload = UpdateGraphPayload {
        case_id: record_id_to_string(case_id),
        relation_ids,
    };

    jobs::enqueue_job(
        &ctx.db,
        EnqueueJobInput {
            case_id: case_id.clone(),
            kind: crate::messages::UpdateGraphMessage::topic().to_string(),
            topic: crate::messages::UpdateGraphMessage::topic().to_string(),
            payload: json!(payload),
            max_attempts: ctx.config.default_max_attempts,
        },
    )
    .await
    .map_err(RuntimeError::from)?;

    Ok(())
}
