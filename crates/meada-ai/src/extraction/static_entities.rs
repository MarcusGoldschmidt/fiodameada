use std::collections::HashMap;

use meada_core::{
    ArtifactValue, EntityCandidate, EntityType, HtmlDocumentValue, MetadataValue,
    OfficeDocumentValue, RegexMatchEntry, TextSpan,
};
use regex::Regex;

use super::static_relations::{StaticArtifactView, StaticEvidenceView};

#[derive(Debug, Clone)]
pub struct StaticEntityInput<'a> {
    pub evidence: &'a StaticEvidenceView,
    pub artifact: &'a StaticArtifactView,
    pub sibling_artifacts: &'a [StaticArtifactView],
}

#[derive(Debug, Clone)]
pub struct StaticEntityOutputDraft {
    pub candidate: EntityCandidate,
    pub rule: String,
}

#[derive(Debug, Clone, Default)]
pub struct StaticEntityOutput {
    pub entities: Vec<StaticEntityOutputDraft>,
}

pub fn extract_static_entities(input: &StaticEntityInput<'_>) -> StaticEntityOutput {
    let mut output = StaticEntityOutput::default();
    let mut seen = HashMap::<String, ()>::new();

    extract_from_regex_artifacts(input, &mut output, &mut seen);
    extract_from_metadata_html_office(input, &mut output, &mut seen);
    extract_from_path_filename(input, &mut output, &mut seen);

    output
}

/// Formats static entity output for LLM context (dedup).
pub fn format_static_entity_summary(output: &StaticEntityOutput) -> String {
    if output.entities.is_empty() {
        return "(nenhuma)".to_string();
    }
    output
        .entities
        .iter()
        .map(|draft| {
            format!(
                "- [{}] {:?} {} (conf={:.2})",
                draft.rule, draft.candidate.entity_type, draft.candidate.name, draft.candidate.confidence.unwrap_or(0.0)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn entity_key(entity_type: EntityType, identifier: &str) -> String {
    format!("{:?}:{identifier}", entity_type)
}

fn push_entity(
    output: &mut StaticEntityOutput,
    seen: &mut HashMap<String, ()>,
    candidate: EntityCandidate,
    rule: &str,
) {
    let key = if let Some((id_key, id_val)) = candidate.identifiers.iter().next() {
        entity_key(candidate.entity_type, &format!("{id_key}:{id_val}"))
    } else {
        entity_key(candidate.entity_type, &candidate.name.to_ascii_lowercase())
    };
    if seen.contains_key(&key) {
        return;
    }
    seen.insert(key, ());
    output.entities.push(StaticEntityOutputDraft {
        candidate,
        rule: rule.to_string(),
    });
}

fn regex_span(entry: &RegexMatchEntry) -> TextSpan {
    TextSpan {
        start: entry.span_start,
        end: entry.span_end,
        text: entry.raw.clone(),
    }
}

fn extract_from_regex_artifacts(
    input: &StaticEntityInput<'_>,
    output: &mut StaticEntityOutput,
    seen: &mut HashMap<String, ()>,
) {
    for artifact in std::iter::once(input.artifact).chain(input.sibling_artifacts.iter()) {
        let ArtifactValue::RegexMatches { data } = &artifact.value else {
            continue;
        };
        let group = data.group.as_str();
        for entry in &data.matches {
            match group.to_ascii_uppercase().as_str() {
                "CPF" => {
                    let cpf = entry.normalized.as_deref().unwrap_or(&entry.raw);
                    push_entity(
                        output,
                        seen,
                        EntityCandidate {
                            entity_type: EntityType::Person,
                            name: format!("Person {cpf}"),
                            identifiers: HashMap::from([("cpf".to_string(), cpf.to_string())]),
                            span: Some(regex_span(entry)),
                            confidence: Some(0.92),
                        },
                        "regex.cpf",
                    );
                }
                "CNPJ" => {
                    let cnpj = entry.normalized.as_deref().unwrap_or(&entry.raw);
                    push_entity(
                        output,
                        seen,
                        EntityCandidate {
                            entity_type: EntityType::Company,
                            name: format!("Company {cnpj}"),
                            identifiers: HashMap::from([("cnpj".to_string(), cnpj.to_string())]),
                            span: Some(regex_span(entry)),
                            confidence: Some(0.92),
                        },
                        "regex.cnpj",
                    );
                }
                "EMAIL" => {
                    let email = entry.raw.as_str();
                    let local = email.split('@').next().unwrap_or("contact");
                    push_entity(
                        output,
                        seen,
                        EntityCandidate {
                            entity_type: EntityType::Person,
                            name: local.to_string(),
                            identifiers: HashMap::from([("email".to_string(), email.to_string())]),
                            span: Some(regex_span(entry)),
                            confidence: Some(0.88),
                        },
                        "regex.email",
                    );
                }
                "TELEFONE" => {
                    let phone = entry.normalized.as_deref().unwrap_or(&entry.raw);
                    push_entity(
                        output,
                        seen,
                        EntityCandidate {
                            entity_type: EntityType::Person,
                            name: format!("Contact {phone}"),
                            identifiers: HashMap::from([("phone".to_string(), phone.to_string())]),
                            span: Some(regex_span(entry)),
                            confidence: Some(0.85),
                        },
                        "regex.telefone",
                    );
                }
                "CEP" => {
                    let cep = entry.normalized.as_deref().unwrap_or(&entry.raw);
                    push_entity(
                        output,
                        seen,
                        EntityCandidate {
                            entity_type: EntityType::Location,
                            name: cep.to_string(),
                            identifiers: HashMap::from([("cep".to_string(), cep.to_string())]),
                            span: Some(regex_span(entry)),
                            confidence: Some(0.9),
                        },
                        "regex.cep",
                    );
                }
                "MONEY" => {
                    push_entity(
                        output,
                        seen,
                        EntityCandidate {
                            entity_type: EntityType::Value,
                            name: entry.raw.clone(),
                            identifiers: HashMap::from([("raw".to_string(), entry.raw.clone())]),
                            span: Some(regex_span(entry)),
                            confidence: Some(0.88),
                        },
                        "regex.money",
                    );
                }
                "URL" => {
                    push_entity(
                        output,
                        seen,
                        EntityCandidate {
                            entity_type: EntityType::Document,
                            name: entry.raw.clone(),
                            identifiers: HashMap::from([("url".to_string(), entry.raw.clone())]),
                            span: Some(regex_span(entry)),
                            confidence: Some(0.85),
                        },
                        "regex.url",
                    );
                }
                _ => {}
            }
        }
    }
}

fn extract_from_metadata_html_office(
    input: &StaticEntityInput<'_>,
    output: &mut StaticEntityOutput,
    seen: &mut HashMap<String, ()>,
) {
    for artifact in std::iter::once(input.artifact).chain(input.sibling_artifacts.iter()) {
        match &artifact.value {
            ArtifactValue::Metadata { data } => apply_metadata_entities(output, seen, data),
            ArtifactValue::HtmlDocument { data } => apply_html_entities(output, seen, data),
            ArtifactValue::OfficeDocument { data } => apply_office_entities(output, seen, data),
            _ => {}
        }
    }
}

fn apply_metadata_entities(
    output: &mut StaticEntityOutput,
    seen: &mut HashMap<String, ()>,
    metadata: &MetadataValue,
) {
    for tag in &["Author", "Creator", "LastAuthor"] {
        if let Some(name) = metadata_tag(metadata, &[tag]) {
            push_entity(
                output,
                seen,
                EntityCandidate {
                    entity_type: EntityType::Person,
                    name: name.clone(),
                    identifiers: HashMap::new(),
                    span: Some(text_span(&name)),
                    confidence: Some(0.98),
                },
                "metadata.author",
            );
        }
    }

    for tag in &["CreatorCompanyName", "Company"] {
        if let Some(name) = metadata_tag(metadata, &[tag]) {
            push_entity(
                output,
                seen,
                EntityCandidate {
                    entity_type: EntityType::Company,
                    name: name.clone(),
                    identifiers: HashMap::new(),
                    span: Some(text_span(&name)),
                    confidence: Some(0.95),
                },
                "metadata.company",
            );
        }
    }
}

fn apply_html_entities(
    output: &mut StaticEntityOutput,
    seen: &mut HashMap<String, ()>,
    html: &HtmlDocumentValue,
) {
    if let Some(title) = html.title.as_deref().filter(|t| !t.trim().is_empty()) {
        push_entity(
            output,
            seen,
            EntityCandidate {
                entity_type: EntityType::Document,
                name: title.to_string(),
                identifiers: HashMap::new(),
                span: Some(text_span(title)),
                confidence: Some(0.9),
            },
            "html.title",
        );
    }

    for meta in &html.meta {
        let is_author = meta.name.as_deref() == Some("author")
            || meta.property.as_deref() == Some("author");
        if is_author && !meta.content.trim().is_empty() {
            let name = meta.content.trim().to_string();
            push_entity(
                output,
                seen,
                EntityCandidate {
                    entity_type: EntityType::Person,
                    name: name.clone(),
                    identifiers: HashMap::new(),
                    span: Some(text_span(&name)),
                    confidence: Some(0.95),
                },
                "html.author",
            );
        }
    }
}

fn apply_office_entities(
    output: &mut StaticEntityOutput,
    seen: &mut HashMap<String, ()>,
    office: &OfficeDocumentValue,
) {
    let cnpj_re = Regex::new(r"\b\d{2}\.\d{3}\.\d{3}/\d{4}-\d{2}\b").unwrap();
    for paragraph in &office.paragraphs {
        if let Some(found) = cnpj_re.find(paragraph) {
            let cnpj = found.as_str();
            push_entity(
                output,
                seen,
                EntityCandidate {
                    entity_type: EntityType::Company,
                    name: format!("Company {cnpj}"),
                    identifiers: HashMap::from([("cnpj".to_string(), cnpj.to_string())]),
                    span: Some(TextSpan {
                        start: found.start() as u32,
                        end: found.end() as u32,
                        text: cnpj.to_string(),
                    }),
                    confidence: Some(0.9),
                },
                "office.cnpj",
            );
            break;
        }
    }
}

fn extract_from_path_filename(
    input: &StaticEntityInput<'_>,
    output: &mut StaticEntityOutput,
    seen: &mut HashMap<String, ()>,
) {
    let path = input
        .evidence
        .source_key
        .rsplit("::")
        .next()
        .unwrap_or(&input.evidence.source_key);
    let Some((basename, _ext)) = path.rsplit_once('.') else {
        if !path.is_empty() && path != "/" {
            push_entity(
                output,
                seen,
                EntityCandidate {
                    entity_type: EntityType::Document,
                    name: path.to_string(),
                    identifiers: HashMap::from([(
                        "source_key".to_string(),
                        input.evidence.source_key.clone(),
                    )]),
                    span: Some(text_span(path)),
                    confidence: Some(0.7),
                },
                "path.filename",
            );
        }
        return;
    };
    if basename.is_empty() {
        return;
    }
    push_entity(
        output,
        seen,
        EntityCandidate {
            entity_type: EntityType::Document,
            name: basename.to_string(),
            identifiers: HashMap::from([(
                "source_key".to_string(),
                input.evidence.source_key.clone(),
            )]),
            span: Some(text_span(basename)),
            confidence: Some(0.7),
        },
        "path.filename",
    );
}

fn metadata_tag(metadata: &MetadataValue, names: &[&str]) -> Option<String> {
    for name in names {
        if let Some(entry) = metadata.tags.get(*name) {
            let value = entry.value.trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

fn text_span(text: &str) -> TextSpan {
    TextSpan {
        start: 0,
        end: text.len().min(u32::MAX as usize) as u32,
        text: text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use meada_core::{MetadataTagEntry, MetadataValue, RegexMatchesValue};

    fn sample_input<'a>(
        evidence: &'a StaticEvidenceView,
        artifact: &'a StaticArtifactView,
    ) -> StaticEntityInput<'a> {
        StaticEntityInput {
            evidence,
            artifact,
            sibling_artifacts: &[],
        }
    }

    #[test]
    fn regex_cpf_creates_person() {
        let evidence = StaticEvidenceView {
            source_key: "doc.txt".to_string(),
            properties: serde_json::json!({}),
            search_text: None,
        };
        let artifact = StaticArtifactView {
            artifact_group: "REGEX".to_string(),
            value: ArtifactValue::RegexMatches {
                data: RegexMatchesValue {
                    group: "CPF".to_string(),
                    matches: vec![RegexMatchEntry {
                        raw: "123.456.789-00".to_string(),
                        normalized: Some("12345678900".to_string()),
                        span_start: 10,
                        span_end: 25,
                    }],
                },
            },
            search_text: None,
        };
        let output = extract_static_entities(&sample_input(&evidence, &artifact));
        assert!(output.entities.iter().any(|e| e.rule == "regex.cpf"));
    }

    #[test]
    fn metadata_author_creates_person() {
        let evidence = StaticEvidenceView {
            source_key: "report.pdf".to_string(),
            properties: serde_json::json!({}),
            search_text: None,
        };
        let mut tags = HashMap::new();
        tags.insert(
            "Author".to_string(),
            MetadataTagEntry {
                value: "João Silva".to_string(),
                group: "PDF".to_string(),
            },
        );
        let artifact = StaticArtifactView {
            artifact_group: "METADATA".to_string(),
            value: ArtifactValue::metadata(MetadataValue { tags }),
            search_text: None,
        };
        let output = extract_static_entities(&sample_input(&evidence, &artifact));
        assert!(output.entities.iter().any(|e| e.rule == "metadata.author"));
    }

    #[test]
    fn path_filename_creates_document() {
        let evidence = StaticEvidenceView {
            source_key: "folder/contract.pdf".to_string(),
            properties: serde_json::json!({}),
            search_text: None,
        };
        let artifact = StaticArtifactView {
            artifact_group: "METADATA".to_string(),
            value: ArtifactValue::Metadata {
                data: MetadataValue::default(),
            },
            search_text: None,
        };
        let output = extract_static_entities(&sample_input(&evidence, &artifact));
        assert!(output.entities.iter().any(|e| e.rule == "path.filename"));
    }
}
