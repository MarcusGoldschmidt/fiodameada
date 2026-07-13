mod extract;

use std::sync::Arc;

use meada_core::{SpreadsheetExtractorConfig, is_spreadsheet_mime};
use meada_extractor::{
    EvidenceInput, Extractor, ExtractorError, ExtractorSession, FatalReason, Pagination,
    PaginationKind, RetryableReason, SkipReason, read_bytes, resolve_content_source,
};
use meada_storage::StorageService;

pub use extract::{ParsedSpreadsheet, emit_spreadsheet_outputs, parse_spreadsheet, spreadsheet_mime};

pub struct SpreadsheetExtractor {
    storage: Arc<dyn StorageService>,
    config: SpreadsheetExtractorConfig,
}

impl SpreadsheetExtractor {
    pub fn new(storage: Arc<dyn StorageService>, config: SpreadsheetExtractorConfig) -> Self {
        Self { storage, config }
    }
}

fn is_spreadsheet(evidence: &EvidenceInput) -> bool {
    [evidence.mime_type.as_deref(), evidence.storage_content_type.as_deref()]
        .into_iter()
        .flatten()
        .any(is_spreadsheet_mime)
}

#[async_trait::async_trait]
impl Extractor for SpreadsheetExtractor {
    fn kind(&self) -> &'static str {
        "spreadsheet"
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
                reason: "spreadsheet extractor disabled".to_string(),
            }));
        }

        if !is_spreadsheet(&evidence) {
            return Err(ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "not a spreadsheet".to_string(),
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
                reason: format!(
                    "spreadsheet exceeds max_bytes ({})",
                    self.config.max_bytes
                ),
            }));
        }

        let mime = spreadsheet_mime(&evidence).ok_or_else(|| {
            ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "missing spreadsheet mime".to_string(),
            })
        })?;

        let parsed = parse_spreadsheet(&bytes, mime, &self.config)?;
        if !emit_spreadsheet_outputs(session, &parsed, &self.config).await? {
            return Err(ExtractorError::Skipped(SkipReason::EmptyContent));
        }

        Ok(())
    }
}
