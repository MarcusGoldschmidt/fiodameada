use meada_core::{FatalReason, FailLoaderRunInput, RuntimeError, SourceConfig};
use meada_db::{loader_paginations, loader_runs, sources};
use meada_telemetry::{record_evidence_persisted, record_job_processed};
use std::path::Path;
use std::time::Instant;
use surrealdb::types::RecordId;
use tracing::Instrument;

use crate::context::WorkerContext;
use crate::registry::resolve_loader;
use crate::service::items::persist_items;
use crate::service::record_error::record_loader_pagination_outcome;
use crate::service::session_events::{SessionEventParent, flush_session_events};
use crate::service::start_run::enqueue_load_pagination;
use crate::session::FsLoaderSession;
use crate::util::{job_status, parse_record_id, source_kind};
use meada_core::{
    CompleteLoaderPaginationInput, CompleteLoaderRunInput, LoaderPaginationMetrics,
    StartLoaderPaginationInput, UpsertLoaderPaginationInput,
};
use meada_core::LoadPaginationPayload;
use meada_loader::LoaderError;
use runtime_loader::load_runtime_params;

pub async fn handle_load_pagination(
    ctx: &WorkerContext,
    job_id: Option<RecordId>,
    payload: LoadPaginationPayload,
) -> Result<(), RuntimeError> {
    let started = Instant::now();
    let span = tracing::info_span!(
        "handle_load_pagination",
        job.kind = "load_pagination",
        job.id = ?job_id,
        case_id = %payload.case_id,
        loader_run_id = %payload.loader_run_id,
        pagination_key = %payload.pagination_key,
    );
    let result = handle_load_pagination_inner(ctx, job_id, payload)
        .instrument(span)
        .await;
    record_job_processed(
        "load_pagination",
        job_status(&result),
        started.elapsed().as_millis() as u64,
    );
    result
}

#[tracing::instrument(skip(ctx, payload, job_id))]
async fn handle_load_pagination_inner(
    ctx: &WorkerContext,
    job_id: Option<RecordId>,
    payload: LoadPaginationPayload,
) -> Result<(), RuntimeError> {
    let case_id = parse_record_id(&payload.case_id)?;
    let loader_run_id = parse_record_id(&payload.loader_run_id)?;

    let run = loader_runs::get_loader_run(&ctx.db, &loader_run_id)
        .await?
        .ok_or_else(|| {
            RuntimeError::Fatal(FatalReason::NotFound {
                resource: "loader run".to_string(),
            })
        })?;

    if run.case_id != case_id {
        return Err(RuntimeError::Fatal(FatalReason::InvalidPagination {
            message: "loader run does not belong to case".to_string(),
        }));
    }

    let source = sources::get_source(&ctx.db, &run.source_id)
        .await?
        .ok_or_else(|| {
            RuntimeError::Fatal(FatalReason::NotFound {
                resource: "source".to_string(),
            })
        })?;

    let pagination = loader_paginations::get_loader_pagination_by_key(
        &ctx.db,
        &case_id,
        &source.id,
        &payload.pagination_key,
    )
    .await?
    .ok_or_else(|| {
        RuntimeError::Fatal(FatalReason::NotFound {
            resource: "loader pagination".to_string(),
        })
    })?;

    if pagination.loader_run_id != loader_run_id {
        return Err(RuntimeError::Fatal(FatalReason::InvalidPagination {
            message: "pagination does not belong to loader run".to_string(),
        }));
    }

    loader_paginations::start_loader_pagination(
        &ctx.db,
        StartLoaderPaginationInput {
            loader_pagination_id: pagination.id.clone(),
            job_id,
        },
    )
    .await?;

    let started = Instant::now();
    let load_result = match &source.config {
        SourceConfig::Runtime {
            script,
            params_file,
            params,
        } => {
            let resolved_params = load_runtime_params(
                params_file.as_deref().map(Path::new),
                params,
            )
            .await
            .map_err(|err| RuntimeError::Fatal(FatalReason::InvalidConfig {
                field: "params".to_string(),
                message: err.to_string(),
            }))?;

            runtime_loader::execute_runtime_loader(
                pagination.pagination.clone(),
                ctx.config.inline_threshold,
                ctx.config.session_events,
                Path::new(script),
                &resolved_params,
            )
            .await
            .map(|finished| finished.result)
        }
        _ => {
            let loader = resolve_loader(&source.config)?;
            let mut session = FsLoaderSession::new(
                pagination.pagination.clone(),
                ctx.config.inline_threshold,
                ctx.config.session_events,
            )
            .map_err(|err| RuntimeError::Other {
                message: err.to_string(),
            })?;

            loader
                .load(&mut session, pagination.pagination.clone())
                .await
                .map(|()| session.finish().result)
        }
    };

    match load_result {
        Ok(result) => {
            let bytes_collected = match persist_items(
                ctx,
                &case_id,
                &source.id,
                &result.items,
            )
            .await
            {
                Ok(bytes_collected) => bytes_collected,
                Err(err) => {
                    record_loader_pagination_outcome(ctx, pagination.id.clone(), &err).await?;
                    return Err(err);
                }
            };

            record_evidence_persisted(source_kind(&source.config), result.items.len() as u64);

            for page in &result.pages {
                if let Err(err) = loader_paginations::upsert_loader_pagination(
                    &ctx.db,
                    UpsertLoaderPaginationInput {
                        case_id: case_id.clone(),
                        source_id: source.id.clone(),
                        loader_run_id: loader_run_id.clone(),
                        pagination: page.clone(),
                    },
                )
                .await
                {
                    let runtime = RuntimeError::from(err);
                    record_loader_pagination_outcome(ctx, pagination.id.clone(), &runtime).await?;
                    return Err(runtime);
                }

                if let Err(err) = enqueue_load_pagination(
                    ctx,
                    &case_id,
                    &loader_run_id,
                    &page.storage_key(),
                )
                .await
                {
                    record_loader_pagination_outcome(ctx, pagination.id.clone(), &err).await?;
                    return Err(err);
                }
            }

            loader_paginations::complete_loader_pagination(
                &ctx.db,
                CompleteLoaderPaginationInput {
                    loader_pagination_id: pagination.id.clone(),
                    items_count: result.items.len() as u64,
                    pages_count: result.pages.len() as u64,
                    metrics: LoaderPaginationMetrics {
                        bytes_collected,
                        run_count: pagination.metrics_run_count + 1,
                        duration_ms: started.elapsed().as_millis() as u64,
                    },
                },
            )
            .await?;

            flush_session_events(
                ctx,
                &case_id,
                SessionEventParent::LoaderPagination(pagination.id.clone()),
                result.events,
            )
            .await?;

            try_complete_loader_run(ctx, &loader_run_id).await?;
            Ok(())
        }
        Err(loader_err) => {
            let runtime = match loader_err {
                LoaderError::Skipped(reason) => RuntimeError::Skipped(reason),
                LoaderError::Retryable(reason) => RuntimeError::Retryable(reason),
                LoaderError::Fatal(reason) => RuntimeError::Fatal(reason),
                LoaderError::Other { message } => RuntimeError::Other { message },
            };
            record_loader_pagination_outcome(ctx, pagination.id.clone(), &runtime).await?;
            if runtime.is_skipped() {
                try_complete_loader_run(ctx, &loader_run_id).await?;
            }
            Err(runtime)
        }
    }
}

#[tracing::instrument(skip(ctx), fields(loader_run_id = ?loader_run_id))]
async fn try_complete_loader_run(
    ctx: &WorkerContext,
    loader_run_id: &RecordId,
) -> Result<(), RuntimeError> {
    let active = loader_paginations::count_active_loader_paginations(&ctx.db, loader_run_id)
        .await?;

    if active == 0 {
        let failed =
            loader_paginations::count_failed_loader_paginations(&ctx.db, loader_run_id).await?;

        if failed > 0 {
            loader_runs::fail_loader_run(
                &ctx.db,
                FailLoaderRunInput {
                    loader_run_id: loader_run_id.clone(),
                    error: format!("{failed} pagination(s) failed"),
                },
            )
            .await?;
        } else {
            loader_runs::complete_loader_run(
                &ctx.db,
                CompleteLoaderRunInput {
                    loader_run_id: loader_run_id.clone(),
                },
            )
            .await?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use meada_loader::{FatalReason, LoaderError, RetryableReason, SkipReason};

    #[test]
    fn skipped_error_is_success_path() {
        let err = LoaderError::Skipped(SkipReason::EmptyPage);
        assert!(err.is_skipped());
        assert!(!err.is_retryable());
        assert!(!err.is_fatal());
    }

    #[test]
    fn retryable_error_is_transient() {
        let err = LoaderError::Retryable(RetryableReason::Timeout {
            operation: "read".to_string(),
        });
        assert!(err.is_retryable());
        assert!(!err.is_fatal());
    }

    #[test]
    fn fatal_error_is_permanent() {
        let err = LoaderError::Fatal(FatalReason::NotFound {
            resource: "file".to_string(),
        });
        assert!(err.is_fatal());
        assert!(!err.is_retryable());
    }
}
