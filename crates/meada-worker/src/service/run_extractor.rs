use meada_bus::Message;
use meada_core::{
    CompleteExtractorRunInput, EnqueueJobInput, ExtractorKind, FatalReason, Pagination,
    PaginationKind, RunExtractorPayload, RuntimeError, SkipReason, StartExtractorRunInput,
    UpsertExtractorRunInput,
};
use meada_db::{evidence_convert, evidences, extractor_runs, jobs};
use meada_extractor::ExtractorSession;
use meada_telemetry::{record_extractor_run, record_job_processed};
use serde_json::json;
use std::time::Instant;
use surrealdb::types::RecordId;
use tracing::Instrument;

use crate::context::WorkerContext;
use crate::extractor_session::FsExtractorSession;
use crate::messages::RunExtractorMessage;
use crate::registry::{declared_mime, resolve_extractor};
use crate::service::artifacts::persist_artifacts;
use crate::service::derived_evidences::persist_derived_evidences;
use crate::service::extractors_config::get_extractors_config;
use crate::service::record_error::record_extractor_run_outcome;
use crate::service::session_events::{SessionEventParent, flush_session_events};
use crate::util::{job_status, parse_record_id, record_id_to_string};

pub async fn handle_run_extractor(
    ctx: &WorkerContext,
    job_id: Option<RecordId>,
    payload: RunExtractorPayload,
) -> Result<(), RuntimeError> {
    let started = Instant::now();
    let extractor_kind = payload.extractor_kind;
    let span = tracing::info_span!(
        "handle_run_extractor",
        job.kind = "run_extractor",
        job.id = ?job_id,
        case_id = %payload.case_id,
        evidence_id = %payload.evidence_id,
        extractor_kind = %extractor_kind,
    );
    let result = handle_run_extractor_inner(ctx, job_id, payload)
        .instrument(span)
        .await;
    let status = job_status(&result);
    record_job_processed("run_extractor", status, started.elapsed().as_millis() as u64);
    record_extractor_run(extractor_kind.as_str(), status);
    result
}

#[tracing::instrument(skip(ctx, payload, job_id))]
async fn handle_run_extractor_inner(
    ctx: &WorkerContext,
    job_id: Option<RecordId>,
    payload: RunExtractorPayload,
) -> Result<(), RuntimeError> {
    let case_id = parse_record_id(&payload.case_id).map_err(RuntimeError::from)?;
    let evidence_id = parse_record_id(&payload.evidence_id).map_err(RuntimeError::from)?;

    let extractor_run = extractor_runs::get_extractor_run_by_key(
        &ctx.db,
        &case_id,
        &evidence_id,
        payload.extractor_kind.as_str(),
    )
    .await
    .map_err(RuntimeError::from)?
    .ok_or_else(|| {
        RuntimeError::Fatal(FatalReason::NotFound {
            resource: "extractor run".to_string(),
        })
    })?;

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

    extractor_runs::start_extractor_run(
        &ctx.db,
        StartExtractorRunInput {
            extractor_run_id: extractor_run.id.clone(),
            job_id,
        },
    )
    .await
    .map_err(RuntimeError::from)?;

    let started = Instant::now();
    match run_extraction(ctx, &payload, &evidence, &extractor_run.id).await {
        Ok((artifacts_count, events)) => {
            extractor_runs::complete_extractor_run(
                &ctx.db,
                CompleteExtractorRunInput {
                    extractor_run_id: extractor_run.id.clone(),
                    artifacts_count,
                    duration_ms: started.elapsed().as_millis() as u64,
                },
            )
            .await
            .map_err(RuntimeError::from)?;

            flush_session_events(
                ctx,
                &case_id,
                SessionEventParent::ExtractorRun(extractor_run.id),
                events,
            )
            .await?;

            Ok(())
        }
        Err(err) => {
            record_extractor_run_outcome(ctx, extractor_run.id.clone(), &err).await?;
            Err(err)
        }
    }
}

#[tracing::instrument(
    skip(ctx, evidence),
    fields(
        extractor_kind = %payload.extractor_kind,
        evidence_id = %payload.evidence_id,
    )
)]
async fn run_extraction(
    ctx: &WorkerContext,
    payload: &RunExtractorPayload,
    evidence: &meada_core::Evidence,
    _extractor_run_id: &RecordId,
) -> Result<(u64, Vec<meada_core::SessionEvent>), RuntimeError> {
    let case_id = parse_record_id(&payload.case_id).map_err(RuntimeError::from)?;
    let evidence_id = parse_record_id(&payload.evidence_id).map_err(RuntimeError::from)?;

    let mut evidence_input = evidence_convert::evidence_to_extractor_input(evidence);
    if let Some(mime) = declared_mime(evidence).map(str::to_string) {
        evidence_input.mime_type = Some(mime.clone());
        evidence_input.storage_content_type = Some(mime);
    }
    let extractors_config = get_extractors_config(ctx, &case_id).await?;

    if !extractors_config.is_enabled(payload.extractor_kind) {
        return Err(RuntimeError::Skipped(SkipReason::NotApplicable {
            reason: format!("extractor {} is disabled", payload.extractor_kind),
        }));
    }

    let extractor = resolve_extractor(payload.extractor_kind, ctx.storage.clone(), &extractors_config)
        .map_err(RuntimeError::from)?;

    let pagination = Pagination::new(
        format!("{}:root", payload.extractor_kind.as_str()),
        PaginationKind::None,
    );

    let mut session = FsExtractorSession::new(
        pagination.clone(),
        evidence_input.clone(),
        ctx.config.inline_threshold,
        ctx.config.session_events,
    )
    .map_err(RuntimeError::from)?;

    extractor
        .extract(&mut session, evidence_input, pagination)
        .await?;

    let result = session.into_result();
    let artifacts_count = result.artifacts.len() as u64;
    persist_artifacts(ctx, &case_id, &evidence_id, &result.artifacts).await?;
    persist_derived_evidences(ctx, evidence, &result.evidences).await?;

    Ok((artifacts_count, result.events))
}

#[tracing::instrument(skip(ctx), fields(case_id = %record_id_to_string(case_id), evidence_id = %record_id_to_string(evidence_id), extractor_kind = %extractor_kind))]
pub(crate) async fn enqueue_run_extractor(
    ctx: &WorkerContext,
    case_id: &RecordId,
    evidence_id: &RecordId,
    extractor_kind: ExtractorKind,
) -> Result<(), RuntimeError> {
    extractor_runs::upsert_extractor_run(
        &ctx.db,
        UpsertExtractorRunInput {
            case_id: case_id.clone(),
            evidence_id: evidence_id.clone(),
            extractor_kind,
        },
    )
    .await
    .map_err(RuntimeError::from)?;

    let payload = RunExtractorPayload {
        case_id: record_id_to_string(case_id),
        evidence_id: record_id_to_string(evidence_id),
        extractor_kind,
    };

    jobs::enqueue_job(
        &ctx.db,
        EnqueueJobInput {
            case_id: case_id.clone(),
            kind: RunExtractorMessage::topic().to_string(),
            topic: RunExtractorMessage::topic().to_string(),
            payload: json!(payload),
            max_attempts: ctx.config.default_max_attempts,
        },
    )
    .await
    .map_err(RuntimeError::from)?;

    Ok(())
}
