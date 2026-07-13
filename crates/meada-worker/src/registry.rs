use std::sync::Arc;

use folder_loader::FolderLoader;
use meada_core::{
    Evidence, ExtractorKind, ExtractorsConfig, SourceConfig, is_office_document_mime,
    is_spreadsheet_mime, is_text_mime, normalize_mime, office_mime_from_extension,
};
use meada_extractor::Extractor;
use meada_loader::Loader;
use meada_storage::StorageService;
use archive_extractor::ArchiveExtractor;
use metadata_extractor::MetadataExtractor;
use pdf_extractor::PdfExtractor;
use primary_extractor::PrimaryExtractor;
use regex_extractor::RegexExtractor;
use ocr_extractor::OcrExtractor;
use html_extractor::HtmlExtractor;
use spreadsheet_extractor::SpreadsheetExtractor;
use office_extractor::OfficeExtractor;
use transcription_extractor::TranscriptionExtractor;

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
        ExtractorKind::Primary => Ok(Box::new(PrimaryExtractor::new(
            storage,
            config.clone(),
        ))),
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
        ExtractorKind::Ocr => Ok(Box::new(OcrExtractor::new(
            storage,
            config.ocr.clone(),
        ))),
        ExtractorKind::Html => Ok(Box::new(HtmlExtractor::new(
            storage,
            config.html.clone(),
        ))),
        ExtractorKind::Spreadsheet => Ok(Box::new(SpreadsheetExtractor::new(
            storage,
            config.spreadsheet.clone(),
        ))),
        ExtractorKind::Office => Ok(Box::new(OfficeExtractor::new(
            storage,
            config.office.clone(),
        ))),
        ExtractorKind::Transcription => Ok(Box::new(TranscriptionExtractor::new(
            storage,
            config.transcription.clone(),
        ))),
        ExtractorKind::DerivedTest => {
            Ok(Box::new(crate::testing::DerivedTestExtractor::new(storage)))
        }
    }
}

fn candidate_extractors_for_mime(mime: &str) -> &'static [ExtractorKind] {
    let mime = normalize_mime(mime);
    if mime == "application/x-derived-test-parent" {
        return &[ExtractorKind::DerivedTest];
    }
    if mime.starts_with("image/") {
        return &[ExtractorKind::Primary, ExtractorKind::Ocr];
    }
    if mime.starts_with("text/html") {
        return &[ExtractorKind::Primary, ExtractorKind::Html];
    }
    if is_spreadsheet_mime(mime) {
        return &[ExtractorKind::Primary, ExtractorKind::Spreadsheet];
    }
    if is_office_document_mime(mime) {
        return &[ExtractorKind::Primary, ExtractorKind::Office];
    }
    if mime.starts_with("audio/") || mime.starts_with("video/") {
        return &[ExtractorKind::Primary, ExtractorKind::Transcription];
    }
    &[ExtractorKind::Primary]
}

pub fn extractors_for_mime(mime: &str, config: &ExtractorsConfig) -> Vec<ExtractorKind> {
    candidate_extractors_for_mime(mime)
        .iter()
        .copied()
        .filter(|kind| config.is_enabled(*kind))
        .collect()
}

#[allow(dead_code)]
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
        "jpg" | "jpeg" => Some("image/jpeg"),
        "png" => Some("image/png"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "tiff" | "tif" => Some("image/tiff"),
        "html" | "htm" => Some("text/html"),
        "xlsx" | "xlsm" => Some(meada_core::MIME_XLSX),
        "ods" => Some(meada_core::MIME_ODS),
        "csv" => Some(meada_core::MIME_CSV),
        "docx" => Some(meada_core::MIME_DOCX),
        "odt" => Some(meada_core::MIME_ODT),
        "mp3" => Some("audio/mpeg"),
        "wav" => Some("audio/wav"),
        "ogg" => Some("audio/ogg"),
        "m4a" => Some("audio/mp4"),
        "mp4" => Some("video/mp4"),
        "webm" => Some("video/webm"),
        "mkv" => Some("video/x-matroska"),
        "mov" => Some("video/quicktime"),
        "avi" => Some("video/x-msvideo"),
        _ => None,
    }
}

pub fn sniff_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"%PDF") {
        return Some("application/pdf");
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some("image/jpeg");
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("image/png");
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some("image/gif");
    }
    if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        return Some("image/webp");
    }
    if (bytes.starts_with(b"II*\x00") || bytes.starts_with(b"MM\x00*"))
        && bytes.len() >= 4
    {
        return Some("image/tiff");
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
    if bytes.starts_with(b"ID3") {
        return Some("audio/mpeg");
    }
    if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE") {
        return Some("audio/wav");
    }
    if bytes.len() >= 8 && bytes.get(4..8) == Some(b"ftyp") {
        let brand = bytes.get(8..12).unwrap_or(b"");
        if brand.starts_with(b"M4A") || brand.starts_with(b"mp4") {
            return Some("audio/mp4");
        }
        return Some("video/mp4");
    }
    if bytes.starts_with(b"OggS") {
        return Some("audio/ogg");
    }
    if bytes.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        return Some("video/webm");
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
    if let Some(mime) = extension.and_then(office_mime_from_extension) {
        return Some(mime.to_string());
    }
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
    use meada_core::{PdfExtractorConfig, PrimaryExtractorConfig, ProcessingStatus};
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

    fn config_with_primary_disabled() -> ExtractorsConfig {
        ExtractorsConfig {
            primary: PrimaryExtractorConfig { enabled: false },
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
    fn sniff_mime_detects_jpeg_and_png() {
        assert_eq!(
            sniff_mime(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some("image/jpeg")
        );
        assert_eq!(
            sniff_mime(b"\x89PNG\r\n\x1a\n"),
            Some("image/png")
        );
    }

    #[test]
    fn effective_mime_sniffs_jpeg_without_extension() {
        assert_eq!(
            effective_mime(Some(&[0xFF, 0xD8, 0xFF, 0xE0, 0x00]), Some("jpg"), None),
            Some("image/jpeg".to_string())
        );
    }

    #[test]
    fn mime_from_extension_maps_common_image_types() {
        assert_eq!(mime_from_extension("jpg"), Some("image/jpeg"));
        assert_eq!(mime_from_extension("PNG"), Some("image/png"));
        assert_eq!(mime_from_extension("webp"), Some("image/webp"));
    }

    #[test]
    fn extractors_for_mime_returns_primary_for_zip() {
        assert_eq!(
            extractors_for_mime("application/zip", &ExtractorsConfig::default()),
            vec![ExtractorKind::Primary]
        );
    }

    #[test]
    fn declared_mime_prefers_mime_type_over_storage_content_type() {
        let mut evidence = evidence_with_mime(Some("application/pdf"));
        evidence.storage_content_type = Some("text/plain".to_string());
        assert_eq!(declared_mime(&evidence), Some("application/pdf"));
    }

    #[test]
    fn extractors_for_mime_returns_primary_for_pdf() {
        assert_eq!(
            extractors_for_mime("application/pdf", &ExtractorsConfig::default()),
            vec![ExtractorKind::Primary]
        );
    }

    #[test]
    fn extractors_for_mime_returns_primary_for_text_plain() {
        assert_eq!(
            extractors_for_mime("text/plain", &ExtractorsConfig::default()),
            vec![ExtractorKind::Primary]
        );
    }

    #[test]
    fn extractors_for_mime_returns_primary_and_ocr_for_image() {
        assert_eq!(
            extractors_for_mime("image/jpeg", &ExtractorsConfig::default()),
            vec![ExtractorKind::Primary, ExtractorKind::Ocr]
        );
    }

    #[test]
    fn extractors_for_mime_returns_primary_and_html_for_text_html() {
        assert_eq!(
            extractors_for_mime("text/html", &ExtractorsConfig::default()),
            vec![ExtractorKind::Primary, ExtractorKind::Html]
        );
    }

    #[test]
    fn effective_mime_prefers_office_extension_over_zip_sniff() {
        let xlsx_bytes = b"PK\x03\x04";
        assert_eq!(
            effective_mime(Some(xlsx_bytes), Some("xlsx"), None),
            Some(meada_core::MIME_XLSX.to_string())
        );
    }

    #[test]
    fn extractors_for_mime_returns_primary_and_spreadsheet_for_csv() {
        assert_eq!(
            extractors_for_mime(meada_core::MIME_CSV, &ExtractorsConfig::default()),
            vec![ExtractorKind::Primary, ExtractorKind::Spreadsheet]
        );
    }

    #[test]
    fn extractors_for_mime_returns_primary_and_office_for_docx() {
        assert_eq!(
            extractors_for_mime(meada_core::MIME_DOCX, &ExtractorsConfig::default()),
            vec![ExtractorKind::Primary, ExtractorKind::Office]
        );
    }

    #[test]
    fn mime_from_extension_maps_html() {
        assert_eq!(mime_from_extension("html"), Some("text/html"));
        assert_eq!(mime_from_extension("htm"), Some("text/html"));
    }

    #[test]
    fn extractors_for_mime_returns_primary_and_transcription_for_audio() {
        let config = ExtractorsConfig {
            transcription: meada_core::TranscriptionExtractorConfig {
                enabled: true,
                ..meada_core::TranscriptionExtractorConfig::default()
            },
            ..ExtractorsConfig::default()
        };
        assert_eq!(
            extractors_for_mime("audio/mpeg", &config),
            vec![ExtractorKind::Primary, ExtractorKind::Transcription]
        );
    }

    #[test]
    fn extractors_for_mime_skips_disabled_transcription() {
        assert_eq!(
            extractors_for_mime("video/mp4", &ExtractorsConfig::default()),
            vec![ExtractorKind::Primary]
        );
    }

    #[test]
    fn sniff_mime_detects_mp3_id3_and_wav() {
        assert_eq!(sniff_mime(b"ID3\x04\x00"), Some("audio/mpeg"));
        assert_eq!(
            sniff_mime(b"RIFF\x00\x00\x00\x00WAVEfmt "),
            Some("audio/wav")
        );
    }
    #[test]
    fn extractors_for_mime_skips_disabled_extractors_for_image() {
        assert_eq!(
            extractors_for_mime("image/jpeg", &config_with_primary_disabled()),
            vec![ExtractorKind::Ocr]
        );
    }

    #[test]
    fn extractors_for_mime_returns_primary_when_pdf_disabled() {
        let config = ExtractorsConfig {
            pdf: PdfExtractorConfig {
                enabled: false,
                ..PdfExtractorConfig::default()
            },
            ..ExtractorsConfig::default()
        };
        assert_eq!(
            extractors_for_mime("application/pdf", &config),
            vec![ExtractorKind::Primary]
        );
    }

    #[test]
    fn is_readable_mime_accepts_json() {
        assert!(is_readable_mime("application/json"));
        assert!(!is_readable_mime("image/png"));
    }
}
