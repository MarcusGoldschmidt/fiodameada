use meada_core::{
    FailExtractorRunInput, FailLoaderPaginationInput, RecordExtractorRunErrorInput,
    RecordLoaderPaginationErrorInput, RuntimeError, SkipExtractorRunInput,
    SkipLoaderPaginationInput,
};
use meada_db::{extractor_runs, loader_paginations};
use surrealdb::types::RecordId;

use crate::context::WorkerContext;

#[tracing::instrument(skip(ctx, err))]
pub async fn record_loader_pagination_outcome(
    ctx: &WorkerContext,
    pagination_id: RecordId,
    err: &RuntimeError,
) -> Result<(), RuntimeError> {
    let message = err.display_reason();

    match err {
        RuntimeError::Skipped(_) => {
            loader_paginations::skip_loader_pagination(
                &ctx.db,
                SkipLoaderPaginationInput {
                    loader_pagination_id: pagination_id,
                    error: message,
                },
            )
            .await?;
        }
        RuntimeError::Fatal(_) => {
            loader_paginations::fail_loader_pagination(
                &ctx.db,
                FailLoaderPaginationInput {
                    loader_pagination_id: pagination_id,
                    error: message,
                },
            )
            .await?;
        }
        RuntimeError::Retryable(_) | RuntimeError::Other { .. } => {
            loader_paginations::record_loader_pagination_error(
                &ctx.db,
                RecordLoaderPaginationErrorInput {
                    loader_pagination_id: pagination_id,
                    error: message,
                },
            )
            .await?;
        }
    }

    Ok(())
}

#[tracing::instrument(skip(ctx, err))]
pub async fn record_extractor_run_outcome(
    ctx: &WorkerContext,
    extractor_run_id: RecordId,
    err: &RuntimeError,
) -> Result<(), RuntimeError> {
    let message = err.display_reason();

    match err {
        RuntimeError::Skipped(_) => {
            extractor_runs::skip_extractor_run(
                &ctx.db,
                SkipExtractorRunInput {
                    extractor_run_id,
                    error: message,
                },
            )
            .await?;
        }
        RuntimeError::Fatal(_) => {
            extractor_runs::fail_extractor_run(
                &ctx.db,
                FailExtractorRunInput {
                    extractor_run_id,
                    error: message,
                },
            )
            .await?;
        }
        RuntimeError::Retryable(_) | RuntimeError::Other { .. } => {
            extractor_runs::record_extractor_run_error(
                &ctx.db,
                RecordExtractorRunErrorInput {
                    extractor_run_id,
                    error: message,
                },
            )
            .await?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use meada_core::{FatalReason, RetryableReason, SkipReason};

    use super::*;

    #[test]
    fn skipped_maps_to_skip_branch() {
        let err = RuntimeError::Skipped(SkipReason::EmptyPage);
        assert!(err.is_skipped());
        assert_eq!(err.display_reason(), "skipped: empty page");
    }

    #[test]
    fn retryable_maps_to_record_branch() {
        let err = RuntimeError::Retryable(RetryableReason::TempIo {
            message: "disk full".to_string(),
        });
        assert!(err.is_retryable());
        assert!(!err.is_fatal());
    }

    #[test]
    fn fatal_maps_to_fail_branch() {
        let err = RuntimeError::Fatal(FatalReason::NotFound {
            resource: "file".to_string(),
        });
        assert!(err.is_fatal());
    }
}
