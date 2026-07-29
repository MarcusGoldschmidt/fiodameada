use std::collections::HashMap;

use meada_core::{
    ArtifactValue, EntityCandidate, EntityType, HtmlDocumentValue, MetadataValue,
    OfficeDocumentValue, RegexMatchEntry, RelationKind, TextSpan,
};
use regex::Regex;
use serde_json::Value;

const PROXIMITY_WINDOW: u32 = 200;

#[derive(Debug, Clone)]
pub struct StaticEvidenceView {
    pub source_key: String,
    pub properties: Value,
    pub search_text: Option<String>,
}

#[derive(Debug, Clone)]
pub struct StaticArtifactView {
    pub artifact_group: String,
    pub value: ArtifactValue,
    pub search_text: Option<String>,
}

#[derive(Debug, Clone)]
pub struct StaticMentionView {
    pub entity_type: EntityType,
    pub display_name: String,
    pub span_start: u32,
    pub span_end: u32,
}

#[derive(Debug, Clone)]
pub struct StaticRelationInput<'a> {
    pub evidence: &'a StaticEvidenceView,
    pub parent_evidence: Option<&'a StaticEvidenceView>,
    pub artifact: &'a StaticArtifactView,
    pub sibling_artifacts: &'a [StaticArtifactView],
    pub mentions: &'a [StaticMentionView],
    pub context_text: &'a str,
}

#[derive(Debug, Clone)]
pub struct StaticMentionDraft {
    pub span: TextSpan,
    pub confidence: f64,
    pub extractor: String,
}

#[derive(Debug, Clone)]
pub struct StaticEntityDraft {
    pub key: String,
    pub candidate: EntityCandidate,
    pub mention: Option<StaticMentionDraft>,
}

#[derive(Debug, Clone)]
pub enum StaticEndpoint {
    EntityKey(String),
    MentionIndex(usize),
}

#[derive(Debug, Clone)]
pub struct StaticRelationDraft {
    pub kind: RelationKind,
    pub from: StaticEndpoint,
    pub to: StaticEndpoint,
    pub confidence: f64,
    pub justification: String,
    pub rule: String,
    pub include_parent_evidence: bool,
}

#[derive(Debug, Clone, Default)]
pub struct StaticRelationOutput {
    pub entities: Vec<StaticEntityDraft>,
    pub relations: Vec<StaticRelationDraft>,
}

pub fn extract_static_relations(input: &StaticRelationInput<'_>) -> StaticRelationOutput {
    let mut output = StaticRelationOutput::default();
    let mut entity_keys = HashMap::<String, ()>::new();

    tier1_structural(input, &mut output, &mut entity_keys);
    tier2_metadata_html_office(input, &mut output, &mut entity_keys);
    tier3_regex_cooccurrence(input, &mut output, &mut entity_keys);
    tier4_lexical(input, &mut output);

    output
}

/// Formats static relation output for LLM/investigator context.
pub fn format_static_relation_summary(output: &StaticRelationOutput) -> String {
    if output.relations.is_empty() && output.entities.is_empty() {
        return "(nenhuma)".to_string();
    }
    let mut lines = Vec::new();
    for entity in &output.entities {
        lines.push(format!(
            "- entidade [{}] {:?} {}",
            entity.key, entity.candidate.entity_type, entity.candidate.name
        ));
    }
    for relation in &output.relations {
        lines.push(format!(
            "- relação [{}] {:?} conf={:.2} — {}",
            relation.rule, relation.kind, relation.confidence, relation.justification
        ));
    }
    lines.join("\n")
}

fn document_key(source_key: &str) -> String {
    format!("doc:{source_key}")
}

fn location_key(name: &str) -> String {
    format!("loc:{name}")
}

fn ensure_document(
    output: &mut StaticRelationOutput,
    keys: &mut HashMap<String, ()>,
    source_key: &str,
    title: Option<&str>,
) -> String {
    let key = document_key(source_key);
    if keys.contains_key(&key) {
        return key;
    }
    keys.insert(key.clone(), ());
    let display = title.unwrap_or(source_key);
    output.entities.push(StaticEntityDraft {
        key: key.clone(),
        candidate: EntityCandidate {
            entity_type: EntityType::Document,
            name: display.to_string(),
            identifiers: HashMap::from([("source_key".to_string(), source_key.to_string())]),
            span: Some(TextSpan {
                start: 0,
                end: display.len().min(u32::MAX as usize) as u32,
                text: display.to_string(),
            }),
            confidence: Some(1.0),
        },
        mention: None,
    });
    key
}

fn ensure_location(
    output: &mut StaticRelationOutput,
    keys: &mut HashMap<String, ()>,
    name: &str,
    cep: Option<&str>,
) -> String {
    let key = location_key(name);
    if keys.contains_key(&key) {
        return key;
    }
    keys.insert(key.clone(), ());
    let mut identifiers = HashMap::new();
    if let Some(cep) = cep {
        identifiers.insert("cep".to_string(), cep.to_string());
    }
    output.entities.push(StaticEntityDraft {
        key: key.clone(),
        candidate: EntityCandidate {
            entity_type: EntityType::Location,
            name: name.to_string(),
            identifiers,
            span: Some(TextSpan {
                start: 0,
                end: name.len().min(u32::MAX as usize) as u32,
                text: name.to_string(),
            }),
            confidence: Some(0.95),
        },
        mention: None,
    });
    key
}

fn ensure_person_from_name(
    output: &mut StaticRelationOutput,
    keys: &mut HashMap<String, ()>,
    name: &str,
    extractor: &str,
) -> String {
    let key = format!("person:{}", name.to_ascii_lowercase());
    if keys.contains_key(&key) {
        return key;
    }
    keys.insert(key.clone(), ());
    output.entities.push(StaticEntityDraft {
        key: key.clone(),
        candidate: EntityCandidate {
            entity_type: EntityType::Person,
            name: name.to_string(),
            identifiers: HashMap::new(),
            span: Some(TextSpan {
                start: 0,
                end: name.len().min(u32::MAX as usize) as u32,
                text: name.to_string(),
            }),
            confidence: Some(0.98),
        },
        mention: Some(StaticMentionDraft {
            span: TextSpan {
                start: 0,
                end: name.len().min(u32::MAX as usize) as u32,
                text: name.to_string(),
            },
            confidence: 0.98,
            extractor: extractor.to_string(),
        }),
    });
    key
}

fn ensure_company_from_name(
    output: &mut StaticRelationOutput,
    keys: &mut HashMap<String, ()>,
    name: &str,
    cnpj: Option<&str>,
    extractor: &str,
) -> String {
    let key = if let Some(cnpj) = cnpj {
        format!("company:{cnpj}")
    } else {
        format!("company:{}", name.to_ascii_lowercase())
    };
    if keys.contains_key(&key) {
        return key;
    }
    keys.insert(key.clone(), ());
    let mut identifiers = HashMap::new();
    if let Some(cnpj) = cnpj {
        identifiers.insert("cnpj".to_string(), cnpj.to_string());
    }
    output.entities.push(StaticEntityDraft {
        key: key.clone(),
        candidate: EntityCandidate {
            entity_type: EntityType::Company,
            name: name.to_string(),
            identifiers,
            span: Some(TextSpan {
                start: 0,
                end: name.len().min(u32::MAX as usize) as u32,
                text: name.to_string(),
            }),
            confidence: Some(0.95),
        },
        mention: Some(StaticMentionDraft {
            span: TextSpan {
                start: 0,
                end: name.len().min(u32::MAX as usize) as u32,
                text: name.to_string(),
            },
            confidence: 0.95,
            extractor: extractor.to_string(),
        }),
    });
    key
}

fn push_relation(
    output: &mut StaticRelationOutput,
    kind: RelationKind,
    from: StaticEndpoint,
    to: StaticEndpoint,
    confidence: f64,
    justification: impl Into<String>,
    rule: impl Into<String>,
    include_parent: bool,
) {
    output.relations.push(StaticRelationDraft {
        kind,
        from,
        to,
        confidence,
        justification: justification.into(),
        rule: rule.into(),
        include_parent_evidence: include_parent,
    });
}

fn tier1_structural(
    input: &StaticRelationInput<'_>,
    output: &mut StaticRelationOutput,
    keys: &mut HashMap<String, ()>,
) {
    let child_key = ensure_document(output, keys, &input.evidence.source_key, None);

    if let Some(parent) = input.parent_evidence {
        let parent_key = ensure_document(output, keys, &parent.source_key, None);
        push_relation(
            output,
            RelationKind::AppearsIn,
            StaticEndpoint::EntityKey(child_key.clone()),
            StaticEndpoint::EntityKey(parent_key),
            1.0,
            "Derived evidence appears in parent evidence",
            "evidence.parent_child",
            true,
        );
    }

    if let Some(archive_path) = input
        .evidence
        .properties
        .get("archive_path")
        .and_then(|v| v.as_str())
    {
        let archive_key = parent_archive_source_key(&input.evidence.source_key, archive_path);
        if archive_key != input.evidence.source_key {
            let archive_doc = ensure_document(output, keys, &archive_key, None);
            push_relation(
                output,
                RelationKind::AppearsIn,
                StaticEndpoint::EntityKey(child_key.clone()),
                StaticEndpoint::EntityKey(archive_doc),
                1.0,
                format!("Archive entry {archive_path} appears in archive"),
                "archive.entry",
                true,
            );
        }
    }

    if input
        .evidence
        .properties
        .get("source_extractor")
        .and_then(|v| v.as_str())
        == Some("pdf")
    {
        if let Some(parent) = input.parent_evidence {
            let pdf_key = ensure_document(output, keys, &parent.source_key, None);
            push_relation(
                output,
                RelationKind::AppearsIn,
                StaticEndpoint::EntityKey(child_key),
                StaticEndpoint::EntityKey(pdf_key),
                1.0,
                "PDF derivative appears in source PDF",
                "pdf.derivative",
                true,
            );
        }
    }

    if input
        .evidence
        .properties
        .get("is_directory")
        .and_then(|v| v.as_bool())
        == Some(true)
    {
        if let Some(parent) = input.parent_evidence {
            let dir_key = ensure_location(output, keys, &input.evidence.source_key, None);
            let archive_key = ensure_document(output, keys, &parent.source_key, None);
            push_relation(
                output,
                RelationKind::AppearsIn,
                StaticEndpoint::EntityKey(dir_key),
                StaticEndpoint::EntityKey(archive_key),
                1.0,
                "Directory entry appears in archive",
                "archive.directory",
                true,
            );
        }
    }

    if let Some(folder) = parent_folder_path(&input.evidence.source_key) {
        let file_key = ensure_document(output, keys, &input.evidence.source_key, None);
        let folder_key = ensure_location(output, keys, &folder, None);
        push_relation(
            output,
            RelationKind::LocatedAt,
            StaticEndpoint::EntityKey(file_key),
            StaticEndpoint::EntityKey(folder_key),
            0.95,
            format!("File located in folder {folder}"),
            "path.folder",
            false,
        );
    }
}

fn parent_archive_source_key(child_source_key: &str, archive_path: &str) -> String {
    if let Some((prefix, _)) = child_source_key.rsplit_once("::") {
        if archive_path.contains('/') {
            format!(
                "{prefix}::{}",
                archive_path.rsplit('/').next_back().unwrap_or(archive_path)
            )
        } else {
            prefix.to_string()
        }
    } else {
        child_source_key.to_string()
    }
}

fn parent_folder_path(source_key: &str) -> Option<String> {
    let path = source_key
        .rsplit_once("::")
        .map_or(source_key, |(_, last)| last);

    let folder = path.rsplit_once('/')?.0;
    if folder.is_empty() {
        None
    } else {
        Some(folder.to_string())
    }
}

fn tier2_metadata_html_office(
    input: &StaticRelationInput<'_>,
    output: &mut StaticRelationOutput,
    keys: &mut HashMap<String, ()>,
) {
    let doc_key = ensure_document(
        output,
        keys,
        &input.evidence.source_key,
        input.artifact.search_text.as_deref(),
    );

    for artifact in std::iter::once(input.artifact).chain(input.sibling_artifacts.iter()) {
        match &artifact.value {
            ArtifactValue::Metadata { data } => {
                apply_metadata_tags(output, keys, &doc_key, data);
            }
            ArtifactValue::HtmlDocument { data } => {
                apply_html_document(output, keys, &input.evidence.source_key, &doc_key, data);
            }
            ArtifactValue::OfficeDocument { data } => {
                apply_office_document(output, keys, &doc_key, data);
            }
            _ => {}
        }
    }
}

fn apply_metadata_tags(
    output: &mut StaticRelationOutput,
    keys: &mut HashMap<String, ()>,
    doc_key: &str,
    metadata: &MetadataValue,
) {
    let title = metadata_tag(metadata, &["Title", "Subject"]);
    if let Some(title) = title.as_deref() {
        if let Some(entity) = output.entities.iter_mut().find(|e| e.key == *doc_key) {
            entity.candidate.name = title.to_string();
        }
    }

    for tag in &["Author", "Creator", "LastAuthor"] {
        if let Some(name) = metadata_tag(metadata, &[tag]) {
            let person_key = ensure_person_from_name(output, keys, &name, "metadata");
            push_relation(
                output,
                RelationKind::AppearsIn,
                StaticEndpoint::EntityKey(person_key),
                StaticEndpoint::EntityKey(doc_key.to_string()),
                0.98,
                format!("{tag} metadata tag links person to document"),
                "metadata.author",
                false,
            );
        }
    }

    for tag in &["CreatorCompanyName", "Company"] {
        if let Some(name) = metadata_tag(metadata, &[tag]) {
            let company_key = ensure_company_from_name(output, keys, &name, None, "metadata");
            push_relation(
                output,
                RelationKind::PartyTo,
                StaticEndpoint::EntityKey(company_key),
                StaticEndpoint::EntityKey(doc_key.to_string()),
                0.95,
                format!("{tag} metadata tag links company to document"),
                "metadata.company",
                false,
            );
        }
    }

    if let (Some(lat), Some(lon)) = (
        metadata_tag(metadata, &["GPSLatitude"]),
        metadata_tag(metadata, &["GPSLongitude"]),
    ) {
        let loc_name = format!("{lat},{lon}");
        let loc_key = ensure_location(output, keys, &loc_name, None);
        if let Some(entity) = output.entities.iter_mut().find(|e| e.key == *doc_key) {
            entity
                .candidate
                .identifiers
                .insert("geo".to_string(), loc_name.clone());
        }
        push_relation(
            output,
            RelationKind::LocatedAt,
            StaticEndpoint::EntityKey(doc_key.to_string()),
            StaticEndpoint::EntityKey(loc_key),
            0.95,
            "GPS metadata links document to location",
            "metadata.gps",
            false,
        );
    }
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

fn apply_html_document(
    output: &mut StaticRelationOutput,
    keys: &mut HashMap<String, ()>,
    source_key: &str,
    doc_key: &str,
    html: &HtmlDocumentValue,
) {
    if let Some(title) = html.title.as_deref().filter(|t| !t.trim().is_empty()) {
        if let Some(entity) = output.entities.iter_mut().find(|e| e.key == *doc_key) {
            entity.candidate.name = title.to_string();
        }
    }

    for meta in &html.meta {
        let is_author =
            meta.name.as_deref() == Some("author") || meta.property.as_deref() == Some("author");
        if is_author && !meta.content.trim().is_empty() {
            let person_key = ensure_person_from_name(output, keys, meta.content.trim(), "html");
            push_relation(
                output,
                RelationKind::AppearsIn,
                StaticEndpoint::EntityKey(person_key),
                StaticEndpoint::EntityKey(doc_key.to_string()),
                0.95,
                "HTML meta author links person to document",
                "html.author",
                false,
            );
        }
    }

    for link in &html.links {
        if link.href.trim().is_empty() {
            continue;
        }
        let target_key =
            ensure_document(output, keys, &format!("{source_key}#{}", link.href), None);
        push_relation(
            output,
            RelationKind::RelatedTo,
            StaticEndpoint::EntityKey(doc_key.to_string()),
            StaticEndpoint::EntityKey(target_key),
            0.85,
            "HTML link connects documents",
            "html.link",
            false,
        );
    }
}

fn apply_office_document(
    output: &mut StaticRelationOutput,
    keys: &mut HashMap<String, ()>,
    doc_key: &str,
    office: &OfficeDocumentValue,
) {
    if let Some(title) = office.title.as_deref().filter(|t| !t.trim().is_empty()) {
        if let Some(entity) = output.entities.iter_mut().find(|e| e.key == *doc_key) {
            entity.candidate.name = title.to_string();
        }
    }

    let cnpj_re = Regex::new(r"\b\d{2}\.\d{3}\.\d{3}/\d{4}-\d{2}\b").unwrap();
    for paragraph in &office.paragraphs {
        if let Some(found) = cnpj_re.find(paragraph) {
            let cnpj = found.as_str();
            let company_key = ensure_company_from_name(
                output,
                keys,
                &format!("Company {cnpj}"),
                Some(cnpj),
                "office",
            );
            push_relation(
                output,
                RelationKind::PartyTo,
                StaticEndpoint::EntityKey(company_key),
                StaticEndpoint::EntityKey(doc_key.to_string()),
                0.9,
                "Office document mentions CNPJ linked to company",
                "office.cnpj",
                false,
            );
            break;
        }
    }
}

fn tier3_regex_cooccurrence(
    input: &StaticRelationInput<'_>,
    output: &mut StaticRelationOutput,
    keys: &mut HashMap<String, ()>,
) {
    let mut regex_groups: Vec<(String, Vec<RegexMatchEntry>)> = Vec::new();
    for artifact in std::iter::once(input.artifact).chain(input.sibling_artifacts.iter()) {
        if let ArtifactValue::RegexMatches { data } = &artifact.value {
            regex_groups.push((data.group.clone(), data.matches.clone()));
        }
    }

    let cpf_matches = regex_groups
        .iter()
        .filter(|(g, _)| g.eq_ignore_ascii_case("CPF"))
        .flat_map(|(_, m)| m.iter())
        .collect::<Vec<_>>();
    let cnpj_matches = regex_groups
        .iter()
        .filter(|(g, _)| g.eq_ignore_ascii_case("CNPJ"))
        .flat_map(|(_, m)| m.iter())
        .collect::<Vec<_>>();
    let email_matches = regex_groups
        .iter()
        .filter(|(g, _)| g.eq_ignore_ascii_case("EMAIL"))
        .flat_map(|(_, m)| m.iter())
        .collect::<Vec<_>>();
    let money_matches = regex_groups
        .iter()
        .filter(|(g, _)| g.eq_ignore_ascii_case("MONEY"))
        .flat_map(|(_, m)| m.iter())
        .collect::<Vec<_>>();
    let cep_matches = regex_groups
        .iter()
        .filter(|(g, _)| g.eq_ignore_ascii_case("CEP"))
        .flat_map(|(_, m)| m.iter())
        .collect::<Vec<_>>();
    let url_matches = regex_groups
        .iter()
        .filter(|(g, _)| g.eq_ignore_ascii_case("URL"))
        .flat_map(|(_, m)| m.iter())
        .collect::<Vec<_>>();

    for cpf in &cpf_matches {
        let cpf_key = ensure_regex_person(output, keys, cpf);
        for cnpj in &cnpj_matches {
            if spans_near(cpf, cnpj) {
                let cnpj_key = ensure_regex_company(output, keys, cnpj);
                push_relation(
                    output,
                    RelationKind::PartyTo,
                    StaticEndpoint::EntityKey(cpf_key.clone()),
                    StaticEndpoint::EntityKey(cnpj_key),
                    0.9,
                    "Co-occurring CPF and CNPJ in same context",
                    "regex.cpf_cnpj",
                    false,
                );
            }
        }
        for money in &money_matches {
            if spans_near(cpf, money) {
                let value_key = ensure_regex_value(output, keys, money);
                push_relation(
                    output,
                    RelationKind::HasValue,
                    StaticEndpoint::EntityKey(cpf_key.clone()),
                    StaticEndpoint::EntityKey(value_key),
                    0.88,
                    "CPF near monetary value",
                    "regex.cpf_money",
                    false,
                );
            }
        }
    }

    for cnpj in &cnpj_matches {
        let cnpj_key = ensure_regex_company(output, keys, cnpj);
        for money in &money_matches {
            if spans_near(cnpj, money) {
                let value_key = ensure_regex_value(output, keys, money);
                push_relation(
                    output,
                    RelationKind::HasValue,
                    StaticEndpoint::EntityKey(cnpj_key.clone()),
                    StaticEndpoint::EntityKey(value_key),
                    0.88,
                    "CNPJ near monetary value",
                    "regex.cnpj_money",
                    false,
                );
            }
        }
        for email in &email_matches {
            if spans_near(cnpj, email) {
                let person_key = ensure_regex_person_from_email(output, keys, email);
                push_relation(
                    output,
                    RelationKind::WorksAt,
                    StaticEndpoint::EntityKey(person_key),
                    StaticEndpoint::EntityKey(cnpj_key.clone()),
                    0.85,
                    "Email near CNPJ suggests employment",
                    "regex.email_cnpj",
                    false,
                );
            }
        }
    }

    for cep in &cep_matches {
        let cep_value = cep.normalized.as_deref().unwrap_or(&cep.raw);
        let loc_key = ensure_location(output, keys, cep_value, Some(cep_value));
        for (idx, mention) in input.mentions.iter().enumerate() {
            if matches!(
                mention.entity_type,
                EntityType::Person | EntityType::Company
            ) && span_near_mention(cep, mention)
            {
                push_relation(
                    output,
                    RelationKind::LocatedAt,
                    StaticEndpoint::MentionIndex(idx),
                    StaticEndpoint::EntityKey(loc_key.clone()),
                    0.85,
                    "CEP near entity mention",
                    "regex.cep_mention",
                    false,
                );
            }
        }
    }

    for url in &url_matches {
        let url_key = ensure_document(output, keys, &format!("url:{}", url.raw), Some(&url.raw));
        for (idx, mention) in input.mentions.iter().enumerate() {
            if span_near_mention(url, mention) {
                push_relation(
                    output,
                    RelationKind::Mentions,
                    StaticEndpoint::MentionIndex(idx),
                    StaticEndpoint::EntityKey(url_key.clone()),
                    0.8,
                    "URL near entity mention",
                    "regex.url_mention",
                    false,
                );
            }
        }
    }
}

fn ensure_regex_person(
    output: &mut StaticRelationOutput,
    keys: &mut HashMap<String, ()>,
    entry: &RegexMatchEntry,
) -> String {
    let cpf = entry.normalized.as_deref().unwrap_or(&entry.raw);
    let key = format!("person:cpf:{cpf}");
    if keys.contains_key(&key) {
        return key;
    }
    keys.insert(key.clone(), ());
    output.entities.push(StaticEntityDraft {
        key: key.clone(),
        candidate: EntityCandidate {
            entity_type: EntityType::Person,
            name: format!("Person {cpf}"),
            identifiers: HashMap::from([("cpf".to_string(), cpf.to_string())]),
            span: Some(regex_span(entry)),
            confidence: Some(0.92),
        },
        mention: Some(StaticMentionDraft {
            span: regex_span(entry),
            confidence: 0.92,
            extractor: "regex".to_string(),
        }),
    });
    key
}

fn ensure_regex_person_from_email(
    output: &mut StaticRelationOutput,
    keys: &mut HashMap<String, ()>,
    entry: &RegexMatchEntry,
) -> String {
    let email = entry.raw.as_str();
    let local = email.split('@').next().unwrap_or("contact");
    let key = format!("person:email:{email}");
    if keys.contains_key(&key) {
        return key;
    }
    keys.insert(key.clone(), ());
    output.entities.push(StaticEntityDraft {
        key: key.clone(),
        candidate: EntityCandidate {
            entity_type: EntityType::Person,
            name: local.to_string(),
            identifiers: HashMap::from([("email".to_string(), email.to_string())]),
            span: Some(regex_span(entry)),
            confidence: Some(0.85),
        },
        mention: Some(StaticMentionDraft {
            span: regex_span(entry),
            confidence: 0.85,
            extractor: "regex".to_string(),
        }),
    });
    key
}

fn ensure_regex_company(
    output: &mut StaticRelationOutput,
    keys: &mut HashMap<String, ()>,
    entry: &RegexMatchEntry,
) -> String {
    let cnpj = entry.normalized.as_deref().unwrap_or(&entry.raw);
    ensure_company_from_name(
        output,
        keys,
        &format!("Company {cnpj}"),
        Some(cnpj),
        "regex",
    )
}

fn ensure_regex_value(
    output: &mut StaticRelationOutput,
    keys: &mut HashMap<String, ()>,
    entry: &RegexMatchEntry,
) -> String {
    let key = format!("value:{}", entry.raw);
    if keys.contains_key(&key) {
        return key;
    }
    keys.insert(key.clone(), ());
    output.entities.push(StaticEntityDraft {
        key: key.clone(),
        candidate: EntityCandidate {
            entity_type: EntityType::Value,
            name: entry.raw.clone(),
            identifiers: HashMap::from([("raw".to_string(), entry.raw.clone())]),
            span: Some(regex_span(entry)),
            confidence: Some(0.88),
        },
        mention: Some(StaticMentionDraft {
            span: regex_span(entry),
            confidence: 0.88,
            extractor: "regex".to_string(),
        }),
    });
    key
}

fn regex_span(entry: &RegexMatchEntry) -> TextSpan {
    TextSpan {
        start: entry.span_start,
        end: entry.span_end,
        text: entry.raw.clone(),
    }
}

fn spans_near(a: &RegexMatchEntry, b: &RegexMatchEntry) -> bool {
    if a.span_start <= b.span_end && b.span_start <= a.span_end {
        return true;
    }
    let gap = if a.span_end <= b.span_start {
        b.span_start - a.span_end
    } else {
        a.span_start - b.span_end
    };
    gap <= PROXIMITY_WINDOW
}

fn span_near_mention(entry: &RegexMatchEntry, mention: &StaticMentionView) -> bool {
    if entry.span_start <= mention.span_end && mention.span_start <= entry.span_end {
        return true;
    }
    let gap = if entry.span_end <= mention.span_start {
        mention.span_start - entry.span_end
    } else {
        entry.span_start - mention.span_end
    };
    gap <= PROXIMITY_WINDOW
}

fn tier4_lexical(input: &StaticRelationInput<'_>, output: &mut StaticRelationOutput) {
    if input.mentions.len() < 2 {
        return;
    }

    let text = input.context_text.to_ascii_lowercase();
    let kind = if text.contains("works at")
        || text.contains(" trabalha ")
        || text.contains("funcionário de")
    {
        RelationKind::WorksAt
    } else if text.contains("sócio de")
        || text.contains("partner of")
        || text.contains("administrador de")
        || text.contains("contrato entre")
    {
        RelationKind::PartyTo
    } else if text.contains("owns") || text.contains(" possui ") || text.contains("proprietário") {
        RelationKind::Owns
    } else if text.contains("localizado em")
        || text.contains("sediada em")
        || text.contains("located at")
    {
        RelationKind::LocatedAt
    } else if text.contains("valor de r$") || text.contains("no montante de") {
        RelationKind::HasValue
    } else {
        RelationKind::RelatedTo
    };

    let mut best_pair: Option<(usize, usize)> = None;
    let mut best_distance = u32::MAX;

    for i in 0..input.mentions.len() {
        for j in (i + 1)..input.mentions.len() {
            let a = &input.mentions[i];
            let b = &input.mentions[j];
            if !is_relation_entity_pair(a, b) {
                continue;
            }
            let distance = mention_distance(a, b);
            if distance < best_distance {
                best_distance = distance;
                best_pair = Some((i, j));
            }
        }
    }

    let Some((from_idx, to_idx)) = best_pair else {
        return;
    };

    let (from_idx, to_idx) = orient_pair(from_idx, to_idx, &input.mentions, kind.clone());

    push_relation(
        output,
        kind,
        StaticEndpoint::MentionIndex(from_idx),
        StaticEndpoint::MentionIndex(to_idx),
        0.72,
        "Lexical pattern with nearest entity pair in context",
        "lexical.span",
        false,
    );
}

fn is_relation_entity_pair(a: &StaticMentionView, b: &StaticMentionView) -> bool {
    matches!(
        (a.entity_type, b.entity_type),
        (EntityType::Person, EntityType::Company)
            | (EntityType::Person, EntityType::Organization)
            | (EntityType::Company, EntityType::Organization)
            | (EntityType::Person, EntityType::Location)
            | (EntityType::Company, EntityType::Location)
            | (EntityType::Person, EntityType::Person)
            | (EntityType::Company, EntityType::Company)
    )
}

fn mention_distance(a: &StaticMentionView, b: &StaticMentionView) -> u32 {
    if a.span_start <= b.span_end && b.span_start <= a.span_end {
        return 0;
    }
    if a.span_end <= b.span_start {
        b.span_start - a.span_end
    } else {
        a.span_start - b.span_end
    }
}

fn orient_pair(
    a: usize,
    b: usize,
    mentions: &[StaticMentionView],
    kind: RelationKind,
) -> (usize, usize) {
    match kind {
        RelationKind::WorksAt
        | RelationKind::Owns
        | RelationKind::HasValue
        | RelationKind::Mentions => {
            if mentions[a].entity_type == EntityType::Person {
                (a, b)
            } else {
                (b, a)
            }
        }
        RelationKind::LocatedAt => {
            if matches!(mentions[a].entity_type, EntityType::Location) {
                (b, a)
            } else {
                (a, b)
            }
        }
        _ => (a, b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use meada_core::{MetadataTagEntry, MetadataValue};

    fn sample_input<'a>(
        evidence: &'a StaticEvidenceView,
        artifact: &'a StaticArtifactView,
        mentions: &'a [StaticMentionView],
        context: &'a str,
    ) -> StaticRelationInput<'a> {
        StaticRelationInput {
            evidence,
            parent_evidence: None,
            artifact,
            sibling_artifacts: &[],
            mentions,
            context_text: context,
        }
    }

    #[test]
    fn metadata_author_creates_appears_in() {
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
        let input = sample_input(&evidence, &artifact, &[], "");
        let output = extract_static_relations(&input);
        assert!(output.relations.iter().any(|r| r.rule == "metadata.author"));
    }

    #[test]
    fn lexical_pairs_nearest_mentions() {
        let evidence = StaticEvidenceView {
            source_key: "doc.txt".to_string(),
            properties: serde_json::json!({}),
            search_text: None,
        };
        let artifact = StaticArtifactView {
            artifact_group: "TEXT".to_string(),
            value: ArtifactValue::Metadata {
                data: MetadataValue::default(),
            },
            search_text: None,
        };
        let mentions = vec![
            StaticMentionView {
                entity_type: EntityType::Person,
                display_name: "Alice".to_string(),
                span_start: 0,
                span_end: 5,
            },
            StaticMentionView {
                entity_type: EntityType::Company,
                display_name: "Acme".to_string(),
                span_start: 14,
                span_end: 18,
            },
        ];
        let input = sample_input(&evidence, &artifact, &mentions, "Alice works at Acme");
        let output = extract_static_relations(&input);
        assert!(
            output
                .relations
                .iter()
                .any(|r| { r.rule == "lexical.span" && matches!(r.kind, RelationKind::WorksAt) })
        );
    }

    #[test]
    fn parent_child_appears_in() {
        let parent = StaticEvidenceView {
            source_key: "archive.zip".to_string(),
            properties: serde_json::json!({}),
            search_text: None,
        };
        let child = StaticEvidenceView {
            source_key: "archive.zip::inner.pdf".to_string(),
            properties: serde_json::json!({"archive_path": "inner.pdf"}),
            search_text: None,
        };
        let artifact = StaticArtifactView {
            artifact_group: "METADATA".to_string(),
            value: ArtifactValue::Metadata {
                data: MetadataValue::default(),
            },
            search_text: None,
        };
        let input = StaticRelationInput {
            evidence: &child,
            parent_evidence: Some(&parent),
            artifact: &artifact,
            sibling_artifacts: &[],
            mentions: &[],
            context_text: "",
        };
        let output = extract_static_relations(&input);
        assert!(
            output
                .relations
                .iter()
                .any(|r| r.rule == "evidence.parent_child")
        );
    }
}
