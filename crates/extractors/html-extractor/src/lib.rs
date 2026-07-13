mod extract;

use std::sync::Arc;

use meada_core::HtmlExtractorConfig;
use meada_extractor::{
    EvidenceInput, Extractor, ExtractorError, ExtractorSession, FatalReason, Pagination,
    PaginationKind, RetryableReason, SkipReason, read_bytes, resolve_content_source,
};
use meada_storage::StorageService;

pub use extract::{ParsedHtml, emit_html_outputs, parse_html};

pub struct HtmlExtractor {
    storage: Arc<dyn StorageService>,
    config: HtmlExtractorConfig,
}

impl HtmlExtractor {
    pub fn new(storage: Arc<dyn StorageService>, config: HtmlExtractorConfig) -> Self {
        Self { storage, config }
    }
}

fn is_html(evidence: &EvidenceInput) -> bool {
    [evidence.mime_type.as_deref(), evidence.storage_content_type.as_deref()]
        .into_iter()
        .flatten()
        .any(|mime| mime.starts_with("text/html"))
}

fn html_mime(evidence: &EvidenceInput) -> Option<&str> {
    evidence
        .mime_type
        .as_deref()
        .or(evidence.storage_content_type.as_deref())
        .filter(|mime| mime.starts_with("text/html"))
}

#[async_trait::async_trait]
impl Extractor for HtmlExtractor {
    fn kind(&self) -> &'static str {
        "html"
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
                reason: "html extractor disabled".to_string(),
            }));
        }

        if !is_html(&evidence) {
            return Err(ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "not HTML".to_string(),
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
                    "HTML exceeds max_bytes ({})",
                    self.config.max_bytes
                ),
            }));
        }

        let parsed = parse_html(&bytes, html_mime(&evidence))?;
        if !emit_html_outputs(session, &parsed, &self.config).await? {
            return Err(ExtractorError::Skipped(SkipReason::EmptyContent));
        }

        Ok(())
    }
}
