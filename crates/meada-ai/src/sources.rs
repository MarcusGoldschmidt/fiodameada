use meada_core::{Artifact, ArtifactValue, ChunkSourceKind, Evidence, extract_indexable_body_text};
use serde_json::json;

#[derive(Debug, Clone)]
pub struct IndexableSource {
    pub text: String,
    pub source_kind: ChunkSourceKind,
    pub artifact_id: Option<surrealdb::types::RecordId>,
}

pub fn resolve_indexable_sources(
    evidence: &Evidence,
    artifacts: &[Artifact],
    body_text: Option<&str>,
    blob_bytes: Option<&[u8]>,
    artifact_filter: Option<&surrealdb::types::RecordId>,
) -> Vec<IndexableSource> {
    let mut sources = Vec::new();

    if artifact_filter.is_none() {
        if let Some(text) = body_text.filter(|value| !value.trim().is_empty()) {
            sources.push(IndexableSource {
                text: text.to_string(),
                source_kind: ChunkSourceKind::EvidenceBody,
                artifact_id: None,
            });
        } else if let Some(bytes) = blob_bytes {
            if let Some(text) = extract_indexable_body_text(
                evidence.mime_type.as_deref(),
                &evidence.properties,
                bytes,
            ) {
                if !text.trim().is_empty() {
                    sources.push(IndexableSource {
                        text,
                        source_kind: ChunkSourceKind::EvidenceBody,
                        artifact_id: None,
                    });
                }
            }
        }
    }

    for artifact in artifacts {
        if let Some(filter) = artifact_filter {
            if &artifact.id != filter {
                continue;
            }
        }

        let Some(text) = artifact_text(&artifact.value.0) else {
            continue;
        };
        if text.trim().is_empty() {
            continue;
        }

        sources.push(IndexableSource {
            text,
            source_kind: artifact_source_kind(&artifact.value.0),
            artifact_id: Some(artifact.id.clone()),
        });
    }

    sources
}

fn artifact_source_kind(value: &ArtifactValue) -> ChunkSourceKind {
    match value {
        ArtifactValue::OfficeDocument { .. } => ChunkSourceKind::ArtifactOffice,
        ArtifactValue::SpreadsheetDocument { .. } => ChunkSourceKind::ArtifactSpreadsheet,
        ArtifactValue::HtmlDocument { .. } => ChunkSourceKind::ArtifactHtml,
        ArtifactValue::RegexMatches { .. } => ChunkSourceKind::ArtifactRegex,
        ArtifactValue::Metadata { .. } => ChunkSourceKind::EvidenceBody,
    }
}

fn artifact_text(value: &ArtifactValue) -> Option<String> {
    match value {
        ArtifactValue::Metadata { data } => serde_json::to_string(&data.tags).ok(),
        ArtifactValue::RegexMatches { data } => {
            let mut parts = vec![data.group.clone()];
            for entry in &data.matches {
                parts.push(entry.raw.clone());
                if let Some(normalized) = &entry.normalized {
                    parts.push(normalized.clone());
                }
            }
            Some(parts.join(" "))
        }
        ArtifactValue::HtmlDocument { data } => {
            let mut parts = Vec::new();
            if let Some(title) = &data.title {
                parts.push(title.clone());
            }
            for entry in &data.meta {
                parts.push(entry.content.clone());
            }
            for link in &data.links {
                parts.push(link.text.clone());
            }
            Some(parts.join(" "))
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
            Some(parts.join(" "))
        }
        ArtifactValue::OfficeDocument { data } => {
            let mut parts = Vec::new();
            if let Some(title) = &data.title {
                parts.push(title.clone());
            }
            parts.extend(data.paragraphs.clone());
            Some(parts.join("\n\n"))
        }
    }
}

pub fn chunk_sources(
    sources: &[IndexableSource],
    chunker: &dyn crate::chunking::Chunker,
) -> Vec<(IndexableSource, crate::chunking::ChunkOutput)> {
    let mut out = Vec::new();
    for source in sources {
        let chunks = chunker.chunk(&crate::chunking::ChunkInput {
            text: source.text.clone(),
            source_kind: source.source_kind.clone(),
            span_base: 0,
        });
        for chunk in chunks {
            out.push((source.clone(), chunk));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use meada_core::{ArtifactGroup, ArtifactValue, HtmlDocumentValue, OfficeDocumentValue};
    use surrealdb::types::RecordId;

    use super::*;

    fn sample_evidence() -> Evidence {
        Evidence {
            id: RecordId::new("evidence", "e1"),
            case_id: RecordId::new("case", "c1"),
            parent_evidence_id: None,
            source_id: RecordId::new("source", "s1"),
            source_key: "notes.txt".to_string(),
            hash_md5: String::new(),
            hash_sha1: String::new(),
            hash_sha256: String::new(),
            storage_key: None,
            storage_size: None,
            storage_content_type: None,
            local_path: None,
            mime_type: Some("text/plain".to_string()),
            size: 0,
            properties: serde_json::json!({}),
            search_text: None,
            status: meada_core::ProcessingStatus::Completed,
            collected_at: Utc::now(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
            root_evidence_id: None,
        }
    }

    #[test]
    fn resolves_evidence_body_from_body_text() {
        let evidence = sample_evidence();
        let sources = resolve_indexable_sources(&evidence, &[], Some("hello world"), None, None);
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].source_kind, ChunkSourceKind::EvidenceBody);
    }

    #[test]
    fn resolves_office_artifact_text() {
        let evidence = sample_evidence();
        let artifact = Artifact {
            id: RecordId::new("artifact", "a1"),
            case_id: evidence.case_id.clone(),
            evidence_id: evidence.id.clone(),
            artifact_group: ArtifactGroup::new("OFFICE"),
            artifact_key: "office:document".to_string(),
            value: meada_core::ArtifactValueField(ArtifactValue::office_document(
                OfficeDocumentValue {
                    title: Some("Report".to_string()),
                    paragraphs: vec!["Paragraph one".to_string()],
                },
            )),
            properties: serde_json::json!({}),
            search_text: None,
            created_at: Utc::now(),
            root_evidence_id: None,
        };
        let sources = resolve_indexable_sources(&evidence, &[artifact], None, None, None);
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].source_kind, ChunkSourceKind::ArtifactOffice);
        assert!(sources[0].text.contains("Paragraph one"));
    }

    #[test]
    fn skips_metadata_artifacts() {
        let evidence = sample_evidence();
        let artifact = Artifact {
            id: RecordId::new("artifact", "a1"),
            case_id: evidence.case_id.clone(),
            evidence_id: evidence.id.clone(),
            artifact_group: ArtifactGroup::new("METADATA"),
            artifact_key: "metadata:full".to_string(),
            value: meada_core::ArtifactValueField(ArtifactValue::metadata(Default::default())),
            properties: serde_json::json!({}),
            search_text: None,
            created_at: Utc::now(),
            root_evidence_id: None,
        };
        let sources = resolve_indexable_sources(&evidence, &[artifact], None, None, None);
        assert!(sources.is_empty());
    }

    #[test]
    fn html_artifact_includes_title() {
        let evidence = sample_evidence();
        let artifact = Artifact {
            id: RecordId::new("artifact", "a1"),
            case_id: evidence.case_id.clone(),
            evidence_id: evidence.id.clone(),
            artifact_group: ArtifactGroup::new("HTML"),
            artifact_key: "html:document".to_string(),
            value: meada_core::ArtifactValueField(ArtifactValue::html_document(
                HtmlDocumentValue {
                    title: Some("Landing".to_string()),
                    ..Default::default()
                },
            )),
            properties: serde_json::json!({}),
            search_text: None,
            created_at: Utc::now(),
            root_evidence_id: None,
        };
        let sources = resolve_indexable_sources(&evidence, &[artifact], None, None, None);
        assert!(sources[0].text.contains("Landing"));
    }
}
