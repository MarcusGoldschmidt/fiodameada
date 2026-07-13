mod context;
mod dispatch;
mod handlers;

use std::sync::Arc;

use dispatch::{HandlerOutcome, handlers_for_mime, run_handler};
use meada_core::ExtractorsConfig;
use meada_extractor::{
    EvidenceInput, Extractor, ExtractorError, ExtractorSession, FatalReason, Pagination,
    PaginationKind, RetryableReason, SkipReason, read_bytes, resolve_content_source,
};
use meada_storage::StorageService;

pub use dispatch::{PrimaryHandler, HandlerOutcome as PrimaryHandlerOutcome, handlers_for_mime as primary_handlers_for_mime};

pub struct PrimaryExtractor {
    storage: Arc<dyn StorageService>,
    config: ExtractorsConfig,
}

impl PrimaryExtractor {
    pub fn new(storage: Arc<dyn StorageService>, config: ExtractorsConfig) -> Self {
        Self { storage, config }
    }
}

#[async_trait::async_trait]
impl Extractor for PrimaryExtractor {
    fn kind(&self) -> &'static str {
        "primary"
    }

    async fn extract(
        &self,
        session: &mut dyn ExtractorSession,
        evidence: EvidenceInput,
        pagination: Pagination,
    ) -> Result<(), ExtractorError> {
        if pagination.kind != PaginationKind::None {
            return Err(ExtractorError::Fatal(FatalReason::UnsupportedPagination {
                kind: format!("expected none, got {:?}", pagination.kind),
            }));
        }

        let source = resolve_content_source(&evidence).ok_or_else(|| {
            ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "no content source".to_string(),
            })
        })?;

        let bytes = read_bytes(source, self.storage.as_ref())
            .await
            .map_err(|err| ExtractorError::Retryable(RetryableReason::TempIo {
                message: err.to_string(),
            }))?;

        let mime = evidence
            .mime_type
            .as_deref()
            .or(evidence.storage_content_type.as_deref());

        let Some(mime) = mime else {
            return Err(ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "unknown mime type".to_string(),
            }));
        };

        let handlers = handlers_for_mime(
            mime,
            &self.config,
            &evidence.properties,
            &bytes,
            &evidence.source_key,
        );

        if handlers.is_empty() {
            return Err(ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "no primary handlers enabled".to_string(),
            }));
        }

        let ctx = context::PrimaryContext {
            bytes: &bytes,
            evidence: &evidence,
            mime,
            config: &self.config,
        };

        let mut emitted = false;

        for handler in handlers {
            if run_handler(handler, &ctx, session).await? == HandlerOutcome::Emitted {
                emitted = true;
            }
        }

        if !emitted {
            return Err(ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "no output from primary handlers".to_string(),
            }));
        }

        Ok(())
    }
}
