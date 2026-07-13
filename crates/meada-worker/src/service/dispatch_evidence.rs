use meada_bus::Message;
use meada_core::{DispatchEvidencePayload, FatalReason, RuntimeError, SkipReason};
use meada_db::evidences;
use meada_telemetry::record_job_processed;
use std::time::Instant;
use surrealdb::types::RecordId;
use tracing::Instrument;

use crate::context::WorkerContext;
use crate::registry::{declared_mime, extractors_for_mime};
use crate::service::extractors_config::get_extractors_config;
use crate::service::run_extractor::enqueue_run_extractor;
use crate::util::{job_status, parse_record_id, record_id_to_string};

pub async fn handle_dispatch_evidence(
    ctx: &WorkerContext,
    job_id: Option<RecordId>,
    payload: DispatchEvidencePayload,
) -> Result<(), RuntimeError> {
    let started = Instant::now();
    let span = tracing::info_span!(
        "handle_dispatch_evidence",
        job.kind = "dispatch_evidence",
        job.id = ?job_id,
        case_id = %payload.case_id,
        evidence_id = %payload.evidence_id,
    );
    let result = handle_dispatch_evidence_inner(ctx, payload)
        .instrument(span)
        .await;
    record_job_processed(
        "dispatch_evidence",
        job_status(&result),
        started.elapsed().as_millis() as u64,
    );
    result
}

#[tracing::instrument(skip(ctx, payload))]
async fn handle_dispatch_evidence_inner(
    ctx: &WorkerContext,
    payload: DispatchEvidencePayload,
) -> Result<(), RuntimeError> {
    let case_id = parse_record_id(&payload.case_id).map_err(RuntimeError::from)?;
    let evidence_id = parse_record_id(&payload.evidence_id).map_err(RuntimeError::from)?;

    let extractors_config = get_extractors_config(ctx, &case_id).await?;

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

    let payload_parent = payload
        .parent_evidence_id
        .as_deref()
        .map(parse_record_id)
        .transpose()
        .map_err(RuntimeError::from)?;

    if payload_parent != evidence.parent_evidence_id {
        return Err(RuntimeError::Fatal(FatalReason::InvalidConfig {
            field: "parent_evidence_id".to_string(),
            message: "payload parent_evidence_id does not match evidence".to_string(),
        }));
    }

    if evidence.size == 0 && evidence.storage_key.is_none() && evidence.local_path.is_none() {
        return Err(RuntimeError::Skipped(SkipReason::NotApplicable {
            reason: "no content".to_string(),
        }));
    }

    let mime = declared_mime(&evidence).map(str::to_string);

    let mime = match mime {
        Some(mime) => mime,
        None => {
            return Err(RuntimeError::Skipped(SkipReason::NotApplicable {
                reason: "unknown mime type".to_string(),
            }));
        }
    };

    let kinds = extractors_for_mime(&mime, &extractors_config);
    if kinds.is_empty() {
        return Ok(());
    }

    for kind in kinds {
        enqueue_run_extractor(ctx, &case_id, &evidence_id, kind).await?;
    }

    Ok(())
}

#[tracing::instrument(skip(ctx), fields(case_id = %record_id_to_string(case_id), evidence_id = %record_id_to_string(evidence_id)))]
pub(crate) async fn enqueue_dispatch_evidence(
    ctx: &WorkerContext,
    case_id: &RecordId,
    evidence_id: &RecordId,
    parent_evidence_id: Option<&RecordId>,
) -> Result<(), RuntimeError> {
    use meada_core::{DispatchEvidencePayload, EnqueueJobInput};
    use meada_db::jobs;
    use serde_json::json;

    let payload = DispatchEvidencePayload {
        case_id: record_id_to_string(case_id),
        evidence_id: record_id_to_string(evidence_id),
        parent_evidence_id: parent_evidence_id.map(record_id_to_string),
    };

    jobs::enqueue_job(
        &ctx.db,
        EnqueueJobInput {
            case_id: case_id.clone(),
            kind: crate::messages::DispatchEvidenceMessage::topic().to_string(),
            topic: crate::messages::DispatchEvidenceMessage::topic().to_string(),
            payload: json!(payload),
            max_attempts: ctx.config.default_max_attempts,
        },
    )
    .await
    .map_err(RuntimeError::from)?;

    Ok(())
}
