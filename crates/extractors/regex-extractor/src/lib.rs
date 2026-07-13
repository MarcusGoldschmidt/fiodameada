pub mod config;
mod extract;
mod groups;
mod scripts;

use std::sync::Arc;

use meada_core::is_text_mime;
use meada_extractor::{
    EvidenceInput, Extractor, ExtractorError, ExtractorSession, Pagination, RetryableReason,
    SkipReason, read_bytes, resolve_content_source,
};
use meada_storage::StorageService;

pub use crate::config::RegexExtractorConfig as Config;
pub use crate::config::{CustomRegexGroup, RegexExtractorConfig};
pub use crate::extract::extract_regex_artifacts;

pub struct RegexExtractor {
    storage: Arc<dyn StorageService>,
    config: RegexExtractorConfig,
}

impl RegexExtractor {
    pub fn new(storage: Arc<dyn StorageService>, config: RegexExtractorConfig) -> Self {
        Self { storage, config }
    }
}

#[async_trait::async_trait]
impl Extractor for RegexExtractor {
    fn kind(&self) -> &'static str {
        "regex"
    }

    async fn extract(
        &self,
        session: &mut dyn ExtractorSession,
        evidence: EvidenceInput,
        _pagination: Pagination,
    ) -> Result<(), ExtractorError> {
        let mime = evidence
            .mime_type
            .as_deref()
            .or(evidence.storage_content_type.as_deref());

        if !mime.is_some_and(is_text_mime) {
            return Err(ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "evidence is not readable text".to_string(),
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

        let artifacts = extract_regex_artifacts(
            &evidence.evidence_id,
            &bytes,
            mime,
            &evidence.properties,
            &self.config,
        )
        .await
        .map_err(map_regex_runtime_error)?;

        if artifacts.is_empty() {
            return Err(ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "no regex matches".to_string(),
            }));
        }

        for spec in artifacts {
            session
                .add_artifact_value(spec)
                .await
                .map_err(ExtractorError::Retryable)?;
        }

        Ok(())
    }
}

fn map_regex_runtime_error(err: meada_runtime::RuntimeError) -> ExtractorError {
    ExtractorError::Fatal(meada_extractor::FatalReason::ParseError {
        message: err.to_string(),
    })
}
