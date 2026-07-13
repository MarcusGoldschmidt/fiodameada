use bytes::Bytes;
use meada_core::{
    extension_from_source_key as office_extension_from_source_key,
    is_office_container_extension, is_office_document_mime, is_spreadsheet_mime,
};
use meada_extractor::{DerivedEvidenceSpec, ExtractorError, ExtractorSession};
use serde_json::Value;

use crate::entry::ExtractedEntry;
use crate::error::ArchiveError;
use crate::extract::extract_archive;
use crate::format::{detect_format, extension_from_source_key, Format};
use crate::limits::Limits;

pub fn map_archive_error(err: ArchiveError) -> ExtractorError {
    match err {
        ArchiveError::Skip(reason) => {
            meada_extractor::ExtractorError::Skipped(meada_extractor::SkipReason::NotApplicable {
                reason,
            })
        }
        ArchiveError::Encrypted => {
            meada_extractor::ExtractorError::Skipped(meada_extractor::SkipReason::NotApplicable {
                reason: "encrypted archive".to_string(),
            })
        }
        ArchiveError::Corrupt(message) => meada_extractor::ExtractorError::Fatal(
            meada_extractor::FatalReason::CorruptContent { message },
        ),
        ArchiveError::SizeLimit { size, limit } => meada_extractor::ExtractorError::Fatal(
            meada_extractor::FatalReason::SizeLimitExceeded { size, limit },
        ),
        ArchiveError::EntryLimit { count, limit } => meada_extractor::ExtractorError::Fatal(
            meada_extractor::FatalReason::SizeLimitExceeded { size: count, limit },
        ),
        ArchiveError::PathTraversal(path) => meada_extractor::ExtractorError::Fatal(
            meada_extractor::FatalReason::UnsupportedFormat {
                format: format!("unsafe path: {path}"),
            },
        ),
    }
}

pub fn entry_properties(format: Format, entry: &ExtractedEntry) -> Value {
    serde_json::json!({
        "archive_format": format.as_str(),
        "archive_path": entry.path,
        "compressed_size": entry.compressed_size,
        "uncompressed_size": entry.uncompressed_size,
        "is_directory": entry.is_directory,
    })
}

pub fn mime_from_extension(ext: &str) -> String {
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

fn extension_from_path(path: &str) -> Option<String> {
    path.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase())
}

pub fn extract_archive_entries(
    bytes: &[u8],
    extension: Option<&str>,
    mime: Option<&str>,
    source_key: &str,
    limits: &Limits,
) -> Result<(Format, Vec<ExtractedEntry>), ExtractorError> {
    let format = detect_format(bytes, extension, mime, source_key).map_err(map_archive_error)?;
    let entries = extract_archive(bytes, format, source_key, limits).map_err(map_archive_error)?;
    Ok((format, entries))
}

pub async fn emit_archive_derivatives(
    session: &mut dyn ExtractorSession,
    format: Format,
    entries: Vec<ExtractedEntry>,
) -> Result<(), ExtractorError> {
    for entry in entries {
        let spec = DerivedEvidenceSpec {
            id: entry.path.clone(),
            content_type: extension_from_path(&entry.path).map(|ext| mime_from_extension(&ext)),
            properties: entry_properties(format, &entry),
            skip_primary_handlers: Vec::new(),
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

pub fn archive_extension_from_evidence(
    properties: &Value,
    source_key: &str,
) -> Option<String> {
    properties
        .get("extension")
        .and_then(|value| value.as_str())
        .map(str::to_string)
        .or_else(|| extension_from_source_key(source_key))
}

pub fn is_archive_mime(mime: &str) -> bool {
    matches!(
        mime,
        "application/zip"
            | "application/x-zip-compressed"
            | "application/x-tar"
            | "application/gzip"
            | "application/x-gzip"
            | "application/x-bzip2"
            | "application/x-xz"
            | "application/x-7z-compressed"
            | "application/vnd.rar"
            | "application/x-rar-compressed"
    )
}

pub fn is_archive_evidence(mime: Option<&str>, source_key: &str, bytes: &[u8]) -> bool {
    if mime.is_some_and(|value| is_spreadsheet_mime(value) || is_office_document_mime(value)) {
        return false;
    }

    if office_extension_from_source_key(source_key)
        .is_some_and(|ext| is_office_container_extension(&ext))
    {
        return false;
    }

    if mime.is_some_and(is_archive_mime) {
        return true;
    }

    detect_format(bytes, None, mime, source_key).is_ok()
}
