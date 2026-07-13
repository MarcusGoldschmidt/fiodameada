mod docx;
mod extract;
mod odt;

use std::sync::Arc;

use meada_core::{OfficeExtractorConfig, is_office_document_mime};
use meada_extractor::{
    EvidenceInput, Extractor, ExtractorError, ExtractorSession, FatalReason, Pagination,
    PaginationKind, RetryableReason, SkipReason, read_bytes, resolve_content_source,
};
use meada_storage::StorageService;

pub use extract::{ParsedOfficeDocument, emit_office_outputs, office_mime, parse_office_document};

pub struct OfficeExtractor {
    storage: Arc<dyn StorageService>,
    config: OfficeExtractorConfig,
}

impl OfficeExtractor {
    pub fn new(storage: Arc<dyn StorageService>, config: OfficeExtractorConfig) -> Self {
        Self { storage, config }
    }
}

fn is_office(evidence: &EvidenceInput) -> bool {
    [evidence.mime_type.as_deref(), evidence.storage_content_type.as_deref()]
        .into_iter()
        .flatten()
        .any(is_office_document_mime)
}

#[async_trait::async_trait]
impl Extractor for OfficeExtractor {
    fn kind(&self) -> &'static str {
        "office"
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

        if !self.config.enabled {
            return Err(ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "office extractor disabled".to_string(),
            }));
        }

        if !is_office(&evidence) {
            return Err(ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "not an office document".to_string(),
            }));
        }

        let source = resolve_content_source(&evidence).ok_or_else(|| {
            ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "no content source".to_string(),
            })
        })?;

        let bytes = read_bytes(source, self.storage.as_ref())
            .await
            .map_err(|err| {
                ExtractorError::Retryable(RetryableReason::TempIo {
                    message: err.to_string(),
                })
            })?;

        if bytes.len() as u64 > self.config.max_bytes {
            return Err(ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: format!("office document exceeds max_bytes ({})", self.config.max_bytes),
            }));
        }

        let mime = office_mime(&evidence).ok_or_else(|| {
            ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "missing office mime".to_string(),
            })
        })?;

        let parsed = parse_office_document(&bytes, mime)?;
        if !emit_office_outputs(session, &parsed, &self.config).await? {
            return Err(ExtractorError::Skipped(SkipReason::EmptyContent));
        }

        Ok(())
    }
}
