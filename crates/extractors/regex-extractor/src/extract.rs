use std::collections::HashSet;

use meada_core::{
    RegexPostProcess, charset_from_mime, decode_text, is_probably_binary, is_text_mime,
};
use meada_extractor::{ArtifactGroup, ArtifactSpec, ArtifactValue, RegexMatchEntry};
use meada_runtime::{RuntimeError, execute_normalize_script, execute_normalize_script_embedded};
use regex::Regex;
use serde_json::Value;

use crate::config::ResolvedRegexGroup;
use crate::groups::builtin_groups;
use crate::RegexExtractorConfig;

fn declared_encoding(properties: &Value) -> Option<&str> {
    properties.get("encoding").and_then(|value| value.as_str())
}

pub async fn extract_regex_artifacts(
    evidence_id: &str,
    bytes: &[u8],
    mime: Option<&str>,
    properties: &Value,
    config: &RegexExtractorConfig,
) -> Result<Vec<ArtifactSpec>, RuntimeError> {
    if !mime.is_some_and(is_text_mime) {
        return Ok(Vec::new());
    }

    if is_probably_binary(bytes) {
        return Ok(Vec::new());
    }

    let text = decode_text(
        bytes,
        declared_encoding(properties).or_else(|| mime.and_then(charset_from_mime)),
    )
    .ok_or_else(|| anyhow::anyhow!("unable to decode text"))?;

    let groups = config.resolved_groups(&builtin_groups());
    let mut seen = HashSet::new();
    let mut artifacts = Vec::new();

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

        artifacts.push(ArtifactSpec {
            id: format!("{evidence_id}:{}", group.id),
            artifact_group: ArtifactGroup::new(&group.group),
            value: ArtifactValue::regex_matches(&group.group, matches),
            content_type: Some("application/json".to_string()),
        });
    }

    Ok(artifacts)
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
                return Err(anyhow::anyhow!(
                    "normalize_match: file does not exist: {}",
                    path.display()
                )
                .into());
            }
            execute_normalize_script(path, &raw).await
        }
    }
}
