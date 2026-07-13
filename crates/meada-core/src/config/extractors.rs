use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ExtractorKind;

/// Default maximum archive entries per extraction.
pub const DEFAULT_ARCHIVE_MAX_ENTRIES: usize = 10_000;

/// Default maximum decompressed bytes per archive entry (512 MiB).
pub const DEFAULT_ARCHIVE_MAX_ENTRY_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExtractorsConfig {
    #[serde(default)]
    pub primary: PrimaryExtractorConfig,
    #[serde(default)]
    pub metadata: MetadataExtractorConfig,
    #[serde(default)]
    pub archive: ArchiveExtractorConfig,
    #[serde(default)]
    pub pdf: PdfExtractorConfig,
    #[serde(default)]
    pub regex: RegexExtractorConfig,
    #[serde(default)]
    pub ocr: OcrExtractorConfig,
    #[serde(default)]
    pub html: HtmlExtractorConfig,
    #[serde(default)]
    pub spreadsheet: SpreadsheetExtractorConfig,
    #[serde(default)]
    pub office: OfficeExtractorConfig,
    #[serde(default)]
    pub transcription: TranscriptionExtractorConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PrimaryExtractorConfig {
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

impl Default for PrimaryExtractorConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MetadataExtractorConfig {
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

impl Default for MetadataExtractorConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArchiveExtractorConfig {
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default = "default_archive_max_entries")]
    pub max_entries: usize,
    #[serde(default = "default_archive_max_entry_bytes")]
    pub max_entry_bytes: u64,
}

impl Default for ArchiveExtractorConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_entries: DEFAULT_ARCHIVE_MAX_ENTRIES,
            max_entry_bytes: DEFAULT_ARCHIVE_MAX_ENTRY_BYTES,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PdfExtractorConfig {
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default = "default_enabled")]
    pub extract_text: bool,
    #[serde(default = "default_enabled")]
    pub extract_images: bool,
}

impl Default for PdfExtractorConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            extract_text: true,
            extract_images: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RegexExtractorConfig {
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub disabled_groups: Vec<String>,
    #[serde(default)]
    pub custom_groups: Vec<CustomRegexGroup>,
}

impl Default for RegexExtractorConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            disabled_groups: Vec::new(),
            custom_groups: Vec::new(),
        }
    }
}

/// Default maximum image bytes for OCR (50 MiB).
pub const DEFAULT_OCR_MAX_IMAGE_BYTES: u64 = 50 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OcrExtractorConfig {
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default = "default_ocr_languages")]
    pub languages: String,
    #[serde(default)]
    pub tessdata_dir: Option<PathBuf>,
    #[serde(default = "default_ocr_max_image_bytes")]
    pub max_image_bytes: u64,
    /// Test-only: when set, bypasses Tesseract and returns this text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mock_text: Option<String>,
}

impl Default for OcrExtractorConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            languages: default_ocr_languages(),
            tessdata_dir: None,
            max_image_bytes: DEFAULT_OCR_MAX_IMAGE_BYTES,
            mock_text: None,
        }
    }
}

fn default_ocr_languages() -> String {
    "por+eng".to_string()
}

fn default_ocr_max_image_bytes() -> u64 {
    DEFAULT_OCR_MAX_IMAGE_BYTES
}

/// Default maximum HTML bytes for parsing (10 MiB).
pub const DEFAULT_HTML_MAX_BYTES: u64 = 10 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HtmlExtractorConfig {
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default = "default_enabled")]
    pub extract_text: bool,
    #[serde(default = "default_enabled")]
    pub extract_structure: bool,
    #[serde(default = "default_html_max_bytes")]
    pub max_bytes: u64,
}

impl Default for HtmlExtractorConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            extract_text: true,
            extract_structure: true,
            max_bytes: DEFAULT_HTML_MAX_BYTES,
        }
    }
}

fn default_html_max_bytes() -> u64 {
    DEFAULT_HTML_MAX_BYTES
}

/// Default maximum spreadsheet bytes for parsing (50 MiB).
pub const DEFAULT_SPREADSHEET_MAX_BYTES: u64 = 50 * 1024 * 1024;

/// Default maximum spreadsheet sheets per document.
pub const DEFAULT_SPREADSHEET_MAX_SHEETS: usize = 50;

/// Default maximum spreadsheet rows per sheet.
pub const DEFAULT_SPREADSHEET_MAX_ROWS: usize = 10_000;

/// Default maximum spreadsheet columns per row.
pub const DEFAULT_SPREADSHEET_MAX_COLS: usize = 256;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SpreadsheetExtractorConfig {
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default = "default_enabled")]
    pub extract_text: bool,
    #[serde(default = "default_enabled")]
    pub extract_structure: bool,
    #[serde(default = "default_spreadsheet_max_bytes")]
    pub max_bytes: u64,
    #[serde(default = "default_spreadsheet_max_sheets")]
    pub max_sheets: usize,
    #[serde(default = "default_spreadsheet_max_rows")]
    pub max_rows: usize,
    #[serde(default = "default_spreadsheet_max_cols")]
    pub max_cols: usize,
}

impl Default for SpreadsheetExtractorConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            extract_text: true,
            extract_structure: true,
            max_bytes: DEFAULT_SPREADSHEET_MAX_BYTES,
            max_sheets: DEFAULT_SPREADSHEET_MAX_SHEETS,
            max_rows: DEFAULT_SPREADSHEET_MAX_ROWS,
            max_cols: DEFAULT_SPREADSHEET_MAX_COLS,
        }
    }
}

fn default_spreadsheet_max_bytes() -> u64 {
    DEFAULT_SPREADSHEET_MAX_BYTES
}

fn default_spreadsheet_max_sheets() -> usize {
    DEFAULT_SPREADSHEET_MAX_SHEETS
}

fn default_spreadsheet_max_rows() -> usize {
    DEFAULT_SPREADSHEET_MAX_ROWS
}

fn default_spreadsheet_max_cols() -> usize {
    DEFAULT_SPREADSHEET_MAX_COLS
}

/// Default maximum office document bytes for parsing (20 MiB).
pub const DEFAULT_OFFICE_MAX_BYTES: u64 = 20 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OfficeExtractorConfig {
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default = "default_enabled")]
    pub extract_text: bool,
    #[serde(default = "default_enabled")]
    pub extract_structure: bool,
    #[serde(default = "default_office_max_bytes")]
    pub max_bytes: u64,
}

impl Default for OfficeExtractorConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            extract_text: true,
            extract_structure: true,
            max_bytes: DEFAULT_OFFICE_MAX_BYTES,
        }
    }
}

fn default_office_max_bytes() -> u64 {
    DEFAULT_OFFICE_MAX_BYTES
}

/// Default maximum media bytes for transcription (100 MiB).
pub const DEFAULT_TRANSCRIPTION_MAX_MEDIA_BYTES: u64 = 100 * 1024 * 1024;

/// Default HTTP timeout for transcription requests (10 minutes).
pub const DEFAULT_TRANSCRIPTION_TIMEOUT_SECS: u64 = 600;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TranscriptionExtractorConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_transcription_base_url")]
    pub base_url: String,
    #[serde(default = "default_transcription_api_key")]
    pub api_key: String,
    #[serde(default = "default_transcription_model")]
    pub model: String,
    #[serde(default = "default_transcription_language")]
    pub language: String,
    #[serde(default = "default_transcription_response_format")]
    pub response_format: String,
    #[serde(default = "default_transcription_max_media_bytes")]
    pub max_media_bytes: u64,
    #[serde(default = "default_transcription_timeout_secs")]
    pub timeout_secs: u64,
    /// Test-only: when set, bypasses HTTP and returns this text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mock_text: Option<String>,
}

impl Default for TranscriptionExtractorConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            base_url: default_transcription_base_url(),
            api_key: default_transcription_api_key(),
            model: default_transcription_model(),
            language: default_transcription_language(),
            response_format: default_transcription_response_format(),
            max_media_bytes: DEFAULT_TRANSCRIPTION_MAX_MEDIA_BYTES,
            timeout_secs: DEFAULT_TRANSCRIPTION_TIMEOUT_SECS,
            mock_text: None,
        }
    }
}

fn default_transcription_base_url() -> String {
    "http://localhost:8001/v1".to_string()
}

fn default_transcription_api_key() -> String {
    "not-empty".to_string()
}

fn default_transcription_model() -> String {
    "Systran/faster-whisper-small".to_string()
}

fn default_transcription_language() -> String {
    "pt".to_string()
}

fn default_transcription_response_format() -> String {
    "json".to_string()
}

fn default_transcription_max_media_bytes() -> u64 {
    DEFAULT_TRANSCRIPTION_MAX_MEDIA_BYTES
}

fn default_transcription_timeout_secs() -> u64 {
    DEFAULT_TRANSCRIPTION_TIMEOUT_SECS
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CustomRegexGroup {
    pub id: String,
    pub group: String,
    pub pattern: String,
    #[serde(default)]
    pub post_process: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegexPostProcess {
    Embedded {
        name: &'static str,
        source: &'static str,
    },
    File(PathBuf),
}

impl RegexPostProcess {
    pub fn embedded(name: &'static str, source: &'static str) -> Self {
        Self::Embedded { name, source }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRegexGroup {
    pub id: String,
    pub group: String,
    pub pattern: String,
    pub post_process: Option<RegexPostProcess>,
}

fn default_enabled() -> bool {
    true
}

fn default_archive_max_entries() -> usize {
    DEFAULT_ARCHIVE_MAX_ENTRIES
}

fn default_archive_max_entry_bytes() -> u64 {
    DEFAULT_ARCHIVE_MAX_ENTRY_BYTES
}

impl ExtractorsConfig {
    pub fn from_metadata(metadata: &Value) -> Self {
        metadata
            .get("extractors")
            .and_then(|value| serde_json::from_value(value.clone()).ok())
            .unwrap_or_default()
    }

    pub fn is_enabled(&self, kind: ExtractorKind) -> bool {
        match kind {
            ExtractorKind::Primary => self.primary.enabled,
            ExtractorKind::Metadata => self.metadata.enabled,
            ExtractorKind::Archive => self.archive.enabled,
            ExtractorKind::Pdf => self.pdf.enabled,
            ExtractorKind::Regex => self.regex.enabled,
            ExtractorKind::Ocr => self.ocr.enabled,
            ExtractorKind::Html => self.html.enabled,
            ExtractorKind::Spreadsheet => self.spreadsheet.enabled,
            ExtractorKind::Office => self.office.enabled,
            ExtractorKind::Transcription => self.transcription.enabled,
            ExtractorKind::DerivedTest => true,
        }
    }
}

impl RegexExtractorConfig {
    pub fn from_metadata(metadata: &Value) -> Self {
        ExtractorsConfig::from_metadata(metadata).regex
    }

    pub fn is_group_disabled(&self, id: &str) -> bool {
        self.disabled_groups.iter().any(|group| group == id)
    }

    pub fn resolved_groups(&self, builtins: &[ResolvedRegexGroup]) -> Vec<ResolvedRegexGroup> {
        let mut groups: Vec<ResolvedRegexGroup> = builtins
            .iter()
            .filter(|group| !self.is_group_disabled(&group.id))
            .cloned()
            .collect();

        for custom in &self.custom_groups {
            if self.is_group_disabled(&custom.id) {
                continue;
            }
            groups.push(ResolvedRegexGroup {
                id: custom.id.clone(),
                group: custom.group.clone(),
                pattern: custom.pattern.clone(),
                post_process: custom
                    .post_process
                    .clone()
                    .map(RegexPostProcess::File),
            });
        }

        groups
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults_enable_all_extractors() {
        let config = ExtractorsConfig::default();
        assert!(config.is_enabled(ExtractorKind::Primary));
        assert!(config.is_enabled(ExtractorKind::Metadata));
        assert!(config.is_enabled(ExtractorKind::Archive));
        assert!(config.is_enabled(ExtractorKind::Pdf));
        assert!(config.is_enabled(ExtractorKind::Regex));
        assert!(config.is_enabled(ExtractorKind::Ocr));
        assert!(config.is_enabled(ExtractorKind::Html));
        assert!(config.is_enabled(ExtractorKind::Spreadsheet));
        assert!(config.is_enabled(ExtractorKind::Office));
        assert!(!config.is_enabled(ExtractorKind::Transcription));
    }

    #[test]
    fn from_metadata_parses_full_extractors_block() {
        let metadata = json!({
            "extractors": {
                "metadata": { "enabled": false },
                "pdf": { "enabled": true, "extract_images": false },
                "regex": { "disabled_groups": ["bitcoin"] }
            }
        });

        let config = ExtractorsConfig::from_metadata(&metadata);
        assert!(!config.is_enabled(ExtractorKind::Metadata));
        assert!(!config.pdf.extract_images);
        assert!(config.regex.disabled_groups.contains(&"bitcoin".to_string()));
    }

    #[test]
    fn from_metadata_returns_defaults_when_missing() {
        let config = ExtractorsConfig::from_metadata(&json!({}));
        assert_eq!(config, ExtractorsConfig::default());
    }
}
