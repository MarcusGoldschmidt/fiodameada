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
