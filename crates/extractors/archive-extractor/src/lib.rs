mod entry;
mod error;
mod extract;
pub mod format;
mod gzip;
mod limits;
mod path;
mod rar;
mod sevenz;
mod tar;
mod zip;

use std::sync::Arc;

use bytes::Bytes;
use meada_core::ArchiveExtractorConfig;
use meada_extractor::{
    DerivedEvidenceSpec, EvidenceInput, Extractor, ExtractorError, ExtractorSession, FatalReason,
    Pagination, PaginationKind, RetryableReason, SkipReason, read_bytes, resolve_content_source,
};
use meada_storage::StorageService;

use crate::error::ArchiveError;
use crate::extract::extract_archive;
use crate::format::{detect_format, extension_from_source_key, Format};
use crate::limits::Limits;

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

fn map_archive_error(err: ArchiveError) -> ExtractorError {
    match err {
        ArchiveError::Skip(reason) => ExtractorError::Skipped(SkipReason::NotApplicable { reason }),
        ArchiveError::Encrypted => ExtractorError::Skipped(SkipReason::NotApplicable {
            reason: "encrypted archive".to_string(),
        }),
        ArchiveError::Corrupt(message) => {
            ExtractorError::Fatal(FatalReason::CorruptContent { message })
        }
        ArchiveError::SizeLimit { size, limit } => {
            ExtractorError::Fatal(FatalReason::SizeLimitExceeded { size, limit })
        }
        ArchiveError::EntryLimit { count, limit } => {
            ExtractorError::Fatal(FatalReason::SizeLimitExceeded { size: count, limit })
        }
        ArchiveError::PathTraversal(path) => ExtractorError::Fatal(FatalReason::UnsupportedFormat {
            format: format!("unsafe path: {path}"),
        }),
    }
}

fn entry_properties(format: Format, entry: &crate::entry::ExtractedEntry) -> serde_json::Value {
    serde_json::json!({
        "archive_format": format.as_str(),
        "archive_path": entry.path,
        "compressed_size": entry.compressed_size,
        "uncompressed_size": entry.uncompressed_size,
        "is_directory": entry.is_directory,
    })
}

fn extension_from_path(path: &str) -> Option<String> {
    path.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase())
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

        let extension = evidence
            .properties
            .get("extension")
            .and_then(|value| value.as_str())
            .map(str::to_string)
            .or_else(|| extension_from_source_key(&evidence.source_key));
        let mime = evidence
            .mime_type
            .clone()
            .or(evidence.storage_content_type.clone());

        let source_key = evidence.source_key.clone();
        let limits = self.limits;

        let (format, entries) = tokio::task::spawn_blocking(move || {
            let format = detect_format(
                &bytes,
                extension.as_deref(),
                mime.as_deref(),
                &source_key,
            )
            .map_err(map_archive_error)?;
            let entries = extract_archive(&bytes, format, &source_key, &limits)
                .map_err(map_archive_error)?;
            Ok::<_, ExtractorError>((format, entries))
        })
        .await
        .map_err(|err| ExtractorError::Fatal(FatalReason::ParseError {
            message: format!("archive extraction task failed: {err}"),
        }))??;

        for entry in entries {
            let spec = DerivedEvidenceSpec {
                id: entry.path.clone(),
                content_type: extension_from_path(&entry.path).map(|ext| mime_from_extension(&ext)),
                properties: entry_properties(format, &entry),
            };

            if entry.is_directory {
                session
                    .add_evidence(spec, Bytes::new())
                    .await
                    .map_err(ExtractorError::Retryable)?;
                continue;
            }

            session
                .add_evidence(spec, Bytes::from(entry.data))
                .await
                .map_err(ExtractorError::Retryable)?;
        }

        Ok(())
    }
}

fn mime_from_extension(ext: &str) -> String {
    match ext {
        "pdf" => "application/pdf".to_string(),
        "txt" => "text/plain".to_string(),
        "json" => "application/json".to_string(),
        "xml" => "application/xml".to_string(),
        "html" | "htm" => "text/html".to_string(),
        "jpg" | "jpeg" => "image/jpeg".to_string(),
        "png" => "image/png".to_string(),
        "zip" => "application/zip".to_string(),
        "tar" => "application/x-tar".to_string(),
        "gz" | "tgz" => "application/gzip".to_string(),
        "7z" => "application/x-7z-compressed".to_string(),
        "rar" => "application/vnd.rar".to_string(),
        other => format!("application/octet-stream; ext={other}"),
    }
}
