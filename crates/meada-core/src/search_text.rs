use crate::{ArtifactValue, ContentHash};

/// Collects all scalar string values from a JSON value recursively.
pub fn flatten_json_strings(value: &serde_json::Value) -> Vec<String> {
    let mut out = Vec::new();
    flatten_json_strings_inner(value, &mut out);
    out
}

fn flatten_json_strings_inner(value: &serde_json::Value, out: &mut Vec<String>) {
    match value {
        serde_json::Value::Null => {}
        serde_json::Value::Bool(b) => out.push(b.to_string()),
        serde_json::Value::Number(n) => out.push(n.to_string()),
        serde_json::Value::String(s) => out.push(s.clone()),
        serde_json::Value::Array(items) => {
            for item in items {
                flatten_json_strings_inner(item, out);
            }
        }
        serde_json::Value::Object(map) => {
            for (key, item) in map {
                out.push(key.clone());
                flatten_json_strings_inner(item, out);
            }
        }
    }
}

fn join_tokens(parts: impl IntoIterator<Item = impl AsRef<str>>) -> String {
    parts
        .into_iter()
        .map(|part| part.as_ref().trim().to_string())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn build_evidence_search_text(
    source_key: &str,
    hash: &ContentHash,
    properties: &serde_json::Value,
    body_text: Option<&str>,
) -> String {
    let mut parts = vec![
        source_key.to_string(),
        hash.md5.clone(),
        hash.sha1.clone(),
        hash.sha256.clone(),
    ];
    parts.extend(flatten_json_strings(properties));
    if let Some(body) = body_text {
        parts.push(body.to_string());
    }
    join_tokens(parts)
}

pub fn build_artifact_search_text(
    artifact_group: &str,
    artifact_key: &str,
    properties: &serde_json::Value,
    value: &ArtifactValue,
) -> String {
    let mut parts = vec![artifact_group.to_string(), artifact_key.to_string()];
    parts.extend(flatten_json_strings(properties));
    parts.extend(flatten_artifact_value(value));
    join_tokens(parts)
}

pub fn build_artifact_search_text_from_json(
    artifact_group: &str,
    artifact_key: &str,
    properties: &serde_json::Value,
    value: &serde_json::Value,
) -> String {
    let parsed = serde_json::from_value::<ArtifactValue>(value.clone()).ok();
    if let Some(parsed) = parsed {
        build_artifact_search_text(artifact_group, artifact_key, properties, &parsed)
    } else {
        let mut parts = vec![artifact_group.to_string(), artifact_key.to_string()];
        parts.extend(flatten_json_strings(properties));
        parts.extend(flatten_json_strings(value));
        join_tokens(parts)
    }
}

fn flatten_artifact_value(value: &ArtifactValue) -> Vec<String> {
    match value {
        ArtifactValue::Metadata { data } => {
            let mut parts = Vec::new();
            for (tag, entry) in &data.tags {
                parts.push(tag.clone());
                parts.push(entry.value.clone());
                parts.push(entry.group.clone());
            }
            parts
        }
        ArtifactValue::RegexMatches { data } => {
            let mut parts = vec![data.group.clone()];
            for entry in &data.matches {
                parts.push(entry.raw.clone());
                if let Some(normalized) = &entry.normalized {
                    parts.push(normalized.clone());
                }
            }
            parts
        }
        ArtifactValue::HtmlDocument { data } => {
            let mut parts = Vec::new();
            if let Some(title) = &data.title {
                parts.push(title.clone());
            }
            for entry in &data.meta {
                if let Some(name) = &entry.name {
                    parts.push(name.clone());
                }
                if let Some(property) = &entry.property {
                    parts.push(property.clone());
                }
                parts.push(entry.content.clone());
            }
            for link in &data.links {
                parts.push(link.href.clone());
                parts.push(link.text.clone());
            }
            parts
        }
        ArtifactValue::SpreadsheetDocument { data } => {
            let mut parts = Vec::new();
            for sheet in &data.sheets {
                parts.push(sheet.name.clone());
                for row in &sheet.rows {
                    for cell in row {
                        if !cell.is_empty() {
                            parts.push(cell.clone());
                        }
                    }
                }
            }
            parts
        }
        ArtifactValue::OfficeDocument { data } => {
            let mut parts = Vec::new();
            if let Some(title) = &data.title {
                parts.push(title.clone());
            }
            parts.extend(data.paragraphs.clone());
            parts
        }
    }
}

/// Returns true when the query looks like a content hash (hex, 32/40/64 chars).
pub fn looks_like_hash(query: &str) -> bool {
    let q = query.trim();
    if !matches!(q.len(), 32 | 40 | 64) {
        return false;
    }
    q.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Simple term-frequency score used when BM25 returns zero.
pub fn fallback_term_score(search_text: &str, query: &str) -> f64 {
    let haystack = search_text.to_ascii_lowercase();
    let terms: Vec<&str> = query
        .split_whitespace()
        .map(str::trim)
        .filter(|term| !term.is_empty())
        .collect();
    if terms.is_empty() {
        return 0.0;
    }

    let mut score = 0.0;
    for term in terms {
        let needle = term.to_ascii_lowercase();
        let count = haystack.match_indices(&needle).count();
        if count > 0 {
            score += count as f64;
        }
    }
    score
}

pub fn extract_snippet(search_text: &str, query: &str, radius: usize) -> Option<String> {
    let haystack = search_text;
    let haystack_lower = haystack.to_ascii_lowercase();
    for term in query.split_whitespace() {
        let needle = term.trim();
        if needle.is_empty() {
            continue;
        }
        if let Some(idx) = haystack_lower.find(&needle.to_ascii_lowercase()) {
            let start = idx.saturating_sub(radius);
            let end = (idx + needle.len() + radius).min(haystack.len());
            let mut snippet = String::new();
            if start > 0 {
                snippet.push_str("…");
            }
            snippet.push_str(haystack[start..end].trim());
            if end < haystack.len() {
                snippet.push('…');
            }
            return Some(snippet);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MetadataTagEntry, MetadataValue, RegexMatchEntry};
    use std::collections::HashMap;

    #[test]
    fn flatten_json_strings_collects_nested_values() {
        let value = serde_json::json!({
            "author": "John",
            "tags": ["pdf", "contract"],
            "meta": { "page": 3 }
        });
        let flat = flatten_json_strings(&value);
        assert!(flat.contains(&"author".to_string()));
        assert!(flat.contains(&"John".to_string()));
        assert!(flat.contains(&"pdf".to_string()));
        assert!(flat.contains(&"3".to_string()));
    }

    #[test]
    fn build_evidence_search_text_includes_hashes_and_properties() {
        let hash = ContentHash::from_bytes(b"hello");
        let text = build_evidence_search_text(
            "docs/report.pdf",
            &hash,
            &serde_json::json!({ "department": "legal" }),
            None,
        );
        assert!(text.contains("docs/report.pdf"));
        assert!(text.contains(&hash.sha256));
        assert!(text.contains("legal"));
    }

    #[test]
    fn build_artifact_search_text_includes_metadata_tags() {
        let mut tags = HashMap::new();
        tags.insert(
            "Author".to_string(),
            MetadataTagEntry {
                value: "Jane Doe".to_string(),
                group: "EXIF".to_string(),
            },
        );
        let value = ArtifactValue::metadata(MetadataValue { tags });
        let text = build_artifact_search_text(
            "METADATA",
            "metadata:full",
            &serde_json::json!({}),
            &value,
        );
        assert!(text.contains("Author"));
        assert!(text.contains("Jane Doe"));
        assert!(text.contains("EXIF"));
    }

    #[test]
    fn build_artifact_search_text_includes_regex_matches() {
        let value = ArtifactValue::regex_matches(
            "email",
            vec![RegexMatchEntry {
                raw: "user@example.com".to_string(),
                normalized: Some("user@example.com".to_string()),
                span_start: 0,
                span_end: 16,
            }],
        );
        let text = build_artifact_search_text(
            "REGEX",
            "regex:email",
            &serde_json::json!({}),
            &value,
        );
        assert!(text.contains("user@example.com"));
        assert!(text.contains("email"));
    }

    #[test]
    fn build_evidence_search_text_includes_body_text() {
        let hash = ContentHash::from_bytes(b"hello");
        let text = build_evidence_search_text(
            "notes.txt",
            &hash,
            &serde_json::json!({}),
            Some("confidential memo"),
        );
        assert!(text.contains("confidential memo"));
    }

    #[test]
    fn looks_like_hash_accepts_hex_lengths() {
        assert!(looks_like_hash("a".repeat(64).as_str()));
        assert!(!looks_like_hash("not-a-hash"));
    }
}
