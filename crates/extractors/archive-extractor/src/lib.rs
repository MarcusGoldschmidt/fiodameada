mod entry;
mod error;
mod extract;
pub mod emit;
pub mod format;
mod gzip;
mod limits;
mod path;
mod rar;
mod sevenz;
mod tar;
mod zip;

use std::sync::Arc;

use meada_core::ArchiveExtractorConfig;
use meada_extractor::{
    EvidenceInput, Extractor, ExtractorError, ExtractorSession, FatalReason, Pagination,
    PaginationKind, RetryableReason, SkipReason, read_bytes, resolve_content_source,
};
use meada_storage::StorageService;

pub use emit::{
    archive_extension_from_evidence, emit_archive_derivatives, entry_properties,
    extract_archive_entries, is_archive_evidence, is_archive_mime, map_archive_error,
    mime_from_extension,
};
pub use extract::extract_archive;
pub use format::{detect_format, extension_from_source_key, Format};
pub use limits::Limits;

pub struct ArchiveExtractor {
    storage: Arc<dyn StorageService>,
    limits: Limits,
}

impl ArchiveExtractor {
    pub fn new(storage: Arc<dyn StorageService>, config: ArchiveExtractorConfig) -> Self {
        Self {
            storage,
            limits: Limits {
                max_entries: config.max_entries,
                max_entry_bytes: config.max_entry_bytes,
            },
        }
    }
}

#[async_trait::async_trait]
impl Extractor for ArchiveExtractor {
    fn kind(&self) -> &'static str {
        "archive"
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
                reason: "no content".to_string(),
            })
        })?;

        let bytes = read_bytes(source, self.storage.as_ref())
            .await
            .map_err(|err| ExtractorError::Retryable(RetryableReason::TempIo {
                message: err.to_string(),
            }))?;

        let extension = archive_extension_from_evidence(&evidence.properties, &evidence.source_key);
        let mime = evidence
            .mime_type
            .clone()
            .or(evidence.storage_content_type.clone());

        let (format, entries) = tokio::task::spawn_blocking({
            let source_key = evidence.source_key.clone();
            let limits = self.limits;
            let mime = mime.clone();
            move || {
                extract_archive_entries(
                    &bytes,
                    extension.as_deref(),
                    mime.as_deref(),
                    &source_key,
                    &limits,
                )
            }
        })
        .await
        .map_err(|err| ExtractorError::Fatal(FatalReason::ParseError {
            message: format!("archive extraction task failed: {err}"),
        }))??;

        emit_archive_derivatives(session, format, entries).await
    }
}
