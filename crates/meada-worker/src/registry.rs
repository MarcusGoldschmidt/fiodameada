use std::sync::Arc;

use folder_loader::FolderLoader;
use meada_core::{Evidence, ExtractorKind, ExtractorsConfig, SourceConfig, is_text_mime};
use meada_extractor::Extractor;
use meada_loader::Loader;
use meada_storage::StorageService;
use archive_extractor::ArchiveExtractor;
use metadata_extractor::MetadataExtractor;
use pdf_extractor::PdfExtractor;
use regex_extractor::RegexExtractor;

pub fn resolve_loader(config: &SourceConfig) -> anyhow::Result<Box<dyn Loader>> {
    match config {
        SourceConfig::Folder { path, copy_blobs } => {
            Ok(Box::new(FolderLoader::with_copy_blobs(path, *copy_blobs)))
        }
        SourceConfig::Runtime { .. } => {
            anyhow::bail!("runtime sources are executed via runtime-loader, not resolve_loader")
        }
    }
}

pub fn resolve_extractor(
    kind: ExtractorKind,
    storage: Arc<dyn StorageService>,
    config: &ExtractorsConfig,
) -> anyhow::Result<Box<dyn Extractor>> {
    match kind {
        ExtractorKind::Metadata => Ok(Box::new(MetadataExtractor::new(storage))),
        ExtractorKind::Archive => Ok(Box::new(ArchiveExtractor::new(
            storage,
            config.archive.clone(),
        ))),
        ExtractorKind::Pdf => Ok(Box::new(PdfExtractor::new(
            storage,
            config.pdf.clone(),
        ))),
        ExtractorKind::Regex => Ok(Box::new(RegexExtractor::new(
            storage,
            config.regex.clone(),
        ))),
        ExtractorKind::DerivedTest => {
            Ok(Box::new(crate::testing::DerivedTestExtractor::new(storage)))
        }
    }
}

fn is_archive_mime(mime: &str) -> bool {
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

fn candidate_extractors_for_mime(mime: &str) -> &'static [ExtractorKind] {
    if mime == "application/x-derived-test-parent" {
        return &[ExtractorKind::DerivedTest];
    }
    if is_archive_mime(mime) {
        return &[ExtractorKind::Archive];
    }
    if mime == "application/pdf" {
        return &[ExtractorKind::Metadata, ExtractorKind::Pdf];
    }
    if is_readable_mime(mime) {
        return &[ExtractorKind::Metadata, ExtractorKind::Regex];
    }
    &[ExtractorKind::Metadata]
}

pub fn extractors_for_mime(mime: &str, config: &ExtractorsConfig) -> Vec<ExtractorKind> {
    candidate_extractors_for_mime(mime)
        .iter()
        .copied()
        .filter(|kind| config.is_enabled(*kind))
        .collect()
}

pub fn is_readable_mime(mime: &str) -> bool {
    is_text_mime(mime)
}

pub fn mime_from_extension(extension: &str) -> Option<&'static str> {
    let ext = extension.to_ascii_lowercase();
    match ext.as_str() {
        "zip" => Some("application/zip"),
        "tar" => Some("application/x-tar"),
        "gz" | "tgz" | "tar.gz" => Some("application/gzip"),
        "bz2" | "tbz2" | "tar.bz2" => Some("application/x-bzip2"),
        "xz" | "txz" | "tar.xz" => Some("application/x-xz"),
        "7z" => Some("application/x-7z-compressed"),
        "rar" => Some("application/vnd.rar"),
        "pdf" => Some("application/pdf"),
        _ => None,
    }
}

pub fn sniff_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"%PDF") {
        return Some("application/pdf");
    }
    if bytes.starts_with(b"PK\x03\x04")
        || bytes.starts_with(b"PK\x05\x06")
        || bytes.starts_with(b"PK\x07\x08")
    {
        return Some("application/zip");
    }
    if bytes.starts_with(b"\x1f\x8b") {
        return Some("application/gzip");
    }
    if bytes.starts_with(b"BZh") {
        return Some("application/x-bzip2");
    }
    if bytes.starts_with(b"\xfd7zXZ\x00") {
        return Some("application/x-xz");
    }
    if bytes.len() >= 6 && bytes.starts_with(b"7z\xbc\xaf\x27\x1c") {
        return Some("application/x-7z-compressed");
    }
    if bytes.starts_with(b"Rar!\x1a\x07") {
        return Some("application/vnd.rar");
    }
    if bytes.len() >= 263
        && (bytes[257..262] == *b"ustar" || bytes.get(257..265) == Some(b"ustar\x00"))
    {
        return Some("application/x-tar");
    }
    None
}

pub fn declared_mime(evidence: &Evidence) -> Option<&str> {
    evidence
        .mime_type
        .as_deref()
        .or(evidence.storage_content_type.as_deref())
}

pub fn effective_mime(
    bytes: Option<&[u8]>,
    extension: Option<&str>,
    declared: Option<&str>,
) -> Option<String> {
    if let Some(bytes) = bytes {
        if let Some(sniffed) = sniff_mime(bytes) {
            return Some(sniffed.to_string());
        }
    }
    if let Some(ext) = extension.and_then(mime_from_extension) {
        return Some(ext.to_string());
    }
    declared.map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use meada_core::{MetadataExtractorConfig, PdfExtractorConfig, ProcessingStatus};
    use surrealdb::types::RecordId;

    fn evidence_with_mime(mime_type: Option<&str>) -> Evidence {
        let now = Utc::now();
        Evidence {
            id: RecordId::new("evidence", "1"),
            case_id: RecordId::new("case", "1"),
            source_id: RecordId::new("source", "1"),
            parent_evidence_id: None,
            source_key: "file.pdf".to_string(),
            hash_md5: String::new(),
            hash_sha1: String::new(),
            hash_sha256: String::new(),
            storage_key: Some("blobs/abc".to_string()),
            storage_size: Some(100),
            storage_content_type: mime_type.map(str::to_string),
            local_path: None,
            mime_type: mime_type.map(str::to_string),
            size: 100,
            properties: serde_json::json!({}),
            search_text: None,
            status: ProcessingStatus::Discovered,
            collected_at: now,
            created_at: now,
            updated_at: now,
        }
    }

    fn config_with_metadata_disabled() -> ExtractorsConfig {
        ExtractorsConfig {
            metadata: MetadataExtractorConfig { enabled: false },
            ..ExtractorsConfig::default()
        }
    }

    #[test]
    fn effective_mime_prefers_sniff_over_declared() {
        let pdf_bytes = b"%PDF-1.4";
        assert_eq!(
            effective_mime(Some(pdf_bytes), None, Some("text/plain")),
            Some("application/pdf".to_string())
        );
    }

    #[test]
    fn effective_mime_falls_back_to_declared_when_sniff_fails() {
        assert_eq!(
            effective_mime(Some(b"hello"), None, Some("text/plain")),
            Some("text/plain".to_string())
        );
    }

    #[test]
    fn effective_mime_uses_sniff_when_declared_missing() {
        let pdf_bytes = b"%PDF-1.4";
        assert_eq!(
            effective_mime(Some(pdf_bytes), None, None),
            Some("application/pdf".to_string())
        );
    }

    #[test]
    fn effective_mime_returns_none_without_blob_or_declared() {
        assert_eq!(effective_mime(None, None, None), None);
    }

    #[test]
    fn effective_mime_uses_extension_when_sniff_fails() {
        assert_eq!(
            effective_mime(Some(b"hello"), Some("zip"), None),
            Some("application/zip".to_string())
        );
    }

    #[test]
    fn sniff_mime_detects_zip() {
        assert_eq!(sniff_mime(b"PK\x03\x04"), Some("application/zip"));
    }

    #[test]
    fn extractors_for_mime_returns_archive_for_zip() {
        assert_eq!(
            extractors_for_mime("application/zip", &ExtractorsConfig::default()),
            vec![ExtractorKind::Archive]
        );
    }

    #[test]
    fn declared_mime_prefers_mime_type_over_storage_content_type() {
        let mut evidence = evidence_with_mime(Some("application/pdf"));
        evidence.storage_content_type = Some("text/plain".to_string());
        assert_eq!(declared_mime(&evidence), Some("application/pdf"));
    }

    #[test]
    fn extractors_for_mime_returns_pdf_and_metadata_for_pdf() {
        assert_eq!(
            extractors_for_mime("application/pdf", &ExtractorsConfig::default()),
            vec![ExtractorKind::Metadata, ExtractorKind::Pdf]
        );
    }

    #[test]
    fn extractors_for_mime_returns_regex_for_text_plain() {
        assert_eq!(
            extractors_for_mime("text/plain", &ExtractorsConfig::default()),
            vec![ExtractorKind::Metadata, ExtractorKind::Regex]
        );
    }

    #[test]
    fn extractors_for_mime_returns_metadata_only_for_image() {
        assert_eq!(
            extractors_for_mime("image/jpeg", &ExtractorsConfig::default()),
            vec![ExtractorKind::Metadata]
        );
    }

    #[test]
    fn extractors_for_mime_skips_disabled_metadata_for_image() {
        assert!(extractors_for_mime("image/jpeg", &config_with_metadata_disabled()).is_empty());
    }

    #[test]
    fn extractors_for_mime_skips_disabled_pdf() {
        let config = ExtractorsConfig {
            pdf: PdfExtractorConfig {
                enabled: false,
                ..PdfExtractorConfig::default()
            },
            ..ExtractorsConfig::default()
        };
        assert_eq!(
            extractors_for_mime("application/pdf", &config),
            vec![ExtractorKind::Metadata]
        );
    }

    #[test]
    fn is_readable_mime_accepts_json() {
        assert!(is_readable_mime("application/json"));
        assert!(!is_readable_mime("image/png"));
    }
}
