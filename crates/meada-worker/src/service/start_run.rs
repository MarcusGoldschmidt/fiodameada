use crate::LoadPaginationMessage;
use crate::context::WorkerContext;
use crate::util::{job_status, parse_record_id, record_id_to_string};
use meada_bus::Message;
use meada_core::{
    EnqueueJobInput, FatalReason, LoadPaginationPayload, Pagination,
    PaginationKind, RuntimeError, StartLoaderRunInput, StartLoaderRunPayload,
    UpsertLoaderPaginationInput,
};
use meada_db::{jobs, loader_paginations, loader_runs, sources};
use meada_telemetry::record_job_processed;
use serde_json::json;
use std::time::Instant;
use surrealdb::types::RecordId;
use tracing::Instrument;

const ROOT_PAGINATION_KEY: &str = "$$MEADA_ROOT_PAGINATION";

pub async fn handle_start_loader_run(
    ctx: &WorkerContext,
    job_id: Option<RecordId>,
    payload: StartLoaderRunPayload,
) -> Result<(), RuntimeError> {
    let started = Instant::now();
    let span = tracing::info_span!(
        "handle_start_loader_run",
        job.kind = "start_loader_run",
        job.id = ?job_id,
        case_id = %payload.case_id,
        source_id = %payload.source_id,
    );
    let result = handle_start_loader_run_inner(ctx, payload)
        .instrument(span)
        .await;
    record_job_processed(
        "start_loader_run",
        job_status(&result),
        started.elapsed().as_millis() as u64,
    );
    result
}

#[tracing::instrument(skip(ctx, payload))]
async fn handle_start_loader_run_inner(
    ctx: &WorkerContext,
    payload: StartLoaderRunPayload,
) -> Result<(), RuntimeError> {
    let case_id = parse_record_id(&payload.case_id)?;
    let source_id = parse_record_id(&payload.source_id)?;

    let source = sources::get_source(&ctx.db, &source_id)
        .await?
        .ok_or_else(|| {
            RuntimeError::Fatal(FatalReason::NotFound {
                resource: "source".to_string(),
            })
        })?;

    if !source.enabled {
        return Err(RuntimeError::Fatal(FatalReason::InvalidConfig {
            field: "enabled".to_string(),
            message: "source is disabled".to_string(),
        }));
    }

    if source.case_id != case_id {
        return Err(RuntimeError::Fatal(FatalReason::InvalidConfig {
            field: "case_id".to_string(),
            message: "source does not belong to case".to_string(),
        }));
    }

    let run = loader_runs::start_loader_run(
        &ctx.db,
        StartLoaderRunInput {
            case_id: case_id.clone(),
            source_id: source_id.clone(),
        },
    )
    .await?;

    let root_pagination = Pagination::new(
        ROOT_PAGINATION_KEY,
        PaginationKind::Cursor {
            cursor: String::new(),
        },
    );

    loader_paginations::upsert_loader_pagination(
        &ctx.db,
        UpsertLoaderPaginationInput {
            case_id: case_id.clone(),
            source_id: source_id.clone(),
            loader_run_id: run.id.clone(),
            pagination: root_pagination.clone(),
        },
    )
    .await?;

    enqueue_load_pagination(ctx, &case_id, &run.id, &root_pagination.storage_key()).await?;

    Ok(())
}

#[tracing::instrument(skip(ctx), fields(case_id = %record_id_to_string(case_id), pagination_key = %pagination_key))]
pub(crate) async fn enqueue_load_pagination(
    ctx: &WorkerContext,
    case_id: &RecordId,
    loader_run_id: &RecordId,
    pagination_key: &str,
) -> Result<(), RuntimeError> {
    let payload = LoadPaginationPayload {
        case_id: record_id_to_string(case_id),
        loader_run_id: record_id_to_string(loader_run_id),
        pagination_key: pagination_key.to_string(),
    };

    jobs::enqueue_job(
        &ctx.db,
        EnqueueJobInput {
            case_id: case_id.clone(),
            kind: LoadPaginationMessage::topic().to_string(),
            topic: LoadPaginationMessage::topic().to_string(),
            payload: json!(payload),
            max_attempts: ctx.config.default_max_attempts,
        },
    )
    .await?;

    Ok(())
}
