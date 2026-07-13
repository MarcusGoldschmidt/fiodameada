pub mod config;
mod groups;
mod scripts;

use std::collections::HashSet;
use std::sync::Arc;

use crate::groups::builtin_groups;
use meada_core::{
    RegexPostProcess, charset_from_mime, decode_text, is_probably_binary, is_text_mime,
};
use meada_extractor::{
    ArtifactGroup, ArtifactSpec, ArtifactValue, EvidenceInput, Extractor, ExtractorError,
    ExtractorSession, Pagination, RegexMatchEntry, RetryableReason, SkipReason, read_bytes,
    resolve_content_source,
};
use meada_runtime::{RuntimeError, execute_normalize_script, execute_normalize_script_embedded};
use meada_storage::StorageService;
use regex::Regex;

pub use crate::config::RegexExtractorConfig as Config;
use crate::config::ResolvedRegexGroup;
pub use crate::config::{CustomRegexGroup, RegexExtractorConfig};

pub struct RegexExtractor {
    storage: Arc<dyn StorageService>,
    config: RegexExtractorConfig,
}

impl RegexExtractor {
    pub fn new(storage: Arc<dyn StorageService>, config: RegexExtractorConfig) -> Self {
        Self { storage, config }
    }
}

fn declared_encoding(properties: &serde_json::Value) -> Option<&str> {
    properties.get("encoding").and_then(|value| value.as_str())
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

        if is_probably_binary(&bytes) {
            return Err(ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "binary content".to_string(),
            }));
        }

        // TODO(golds): improve memory usage here.
        let text = decode_text(
            &bytes,
            declared_encoding(&evidence.properties).or_else(|| mime.and_then(charset_from_mime)),
        )
        .ok_or_else(|| {
                ExtractorError::Skipped(SkipReason::NotApplicable {
                    reason: "unable to decode text".to_string(),
                })
            })?;

        drop(bytes);

        let groups = self.config.resolved_groups(&builtin_groups());
        let mut seen = HashSet::new();

        for group in groups {
            let Ok(regex) = Regex::new(&group.pattern) else {
                continue;
            };

            let mut matches = Vec::new();
            for found in regex.find_iter(&text) {
                let raw = found.as_str().to_string();
                let key = (group.id.clone(), raw.clone(), found.start());
                if !seen.insert(key) {
                    continue;
                }

                let normalized = normalize_match(&group, &raw).await?;
                matches.push(RegexMatchEntry {
                    raw,
                    normalized,
                    span_start: found.start() as u32,
                    span_end: found.end() as u32,
                });
            }

            if matches.is_empty() {
                continue;
            }

            let spec = ArtifactSpec {
                id: format!("{}:{}", evidence.evidence_id, group.id),
                artifact_group: ArtifactGroup::new(&group.group),
                value: ArtifactValue::regex_matches(&group.group, matches),
                content_type: Some("application/json".to_string()),
            };

            session
                .add_artifact_value(spec)
                .await
                .map_err(ExtractorError::Retryable)?;
        }

        Ok(())
    }
}

async fn normalize_match(
    group: &ResolvedRegexGroup,
    raw: &str,
) -> Result<Option<String>, RuntimeError> {
    let Some(post_process) = group.post_process.as_ref() else {
        return Ok(None);
    };
    let raw = raw.to_string();

    match post_process {
        RegexPostProcess::Embedded { name, source } => {
            execute_normalize_script_embedded(name, source, &raw).await
        }
        RegexPostProcess::File(path) => {
            if !path.exists() {
                return Err(RuntimeError::msg(format!(
                    "normalize_match: file does not exist: {}",
                    path.display()
                )));
            }
            execute_normalize_script(path, &raw).await
        }
    }
}
