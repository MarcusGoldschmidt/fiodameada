use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use surrealdb::types::{RecordId, SurrealValue};

/// Categoria do artefato dentro do extractor que o produziu.
///
/// Grupo lógico para filtro e roteamento downstream (ex: "METADATA", "TEXT").
/// O escopo é local ao extractor: dois extractors podem usar o mesmo nome de grupo
/// sem conflito, pois o filtro sempre considera `Extractor::kind` junto.
#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ArtifactGroup(pub String);

impl ArtifactGroup {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Entrada de uma tag extraída pelo exiftool.
#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct MetadataTagEntry {
    pub value: String,
    pub group: String,
}

/// Metadados extraídos de um arquivo via exiftool.
#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct MetadataValue {
    pub tags: HashMap<String, MetadataTagEntry>,
}

#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct RegexMatchEntry {
    pub raw: String,
    pub normalized: Option<String>,
    pub span_start: u32,
    pub span_end: u32,
}

#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct RegexMatchesValue {
    pub group: String,
    pub matches: Vec<RegexMatchEntry>,
}

#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "type")]
pub enum ArtifactValue {
    Metadata {
        #[serde(flatten)]
        data: MetadataValue,
    },
    RegexMatches {
        #[serde(flatten)]
        data: RegexMatchesValue,
    },
}

impl ArtifactValue {
    pub fn metadata(data: MetadataValue) -> Self {
        Self::Metadata { data }
    }

    pub fn regex_matches(group: impl Into<String>, matches: Vec<RegexMatchEntry>) -> Self {
        Self::RegexMatches {
            data: RegexMatchesValue {
                group: group.into(),
                matches,
            },
        }
    }

    pub fn discriminant(&self) -> &'static str {
        match self {
            Self::Metadata { .. } => "metadata",
            Self::RegexMatches { .. } => "regex_matches",
        }
    }

    pub fn artifact_key(&self) -> String {
        match self {
            Self::Metadata { .. } => "metadata:full".to_string(),
            Self::RegexMatches { data } => format!("regex:{}", data.group.to_ascii_lowercase()),
        }
    }
}

/// Wrapper transparente para o campo `value` no SurrealDB.
#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(transparent)]
pub struct ArtifactValueField(pub ArtifactValue);

impl From<ArtifactValue> for ArtifactValueField {
    fn from(value: ArtifactValue) -> Self {
        Self(value)
    }
}

impl std::ops::Deref for ArtifactValueField {
    type Target = ArtifactValue;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(SurrealValue, Debug, Clone)]
pub struct Artifact {
    pub id: RecordId,
    pub case_id: RecordId,
    pub evidence_id: RecordId,
    pub artifact_group: ArtifactGroup,
    pub artifact_key: String,
    pub value: ArtifactValueField,
    pub properties: serde_json::Value,
    pub search_text: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct CreateArtifactInput {
    pub case_id: RecordId,
    pub evidence_id: RecordId,
    pub artifact_group: ArtifactGroup,
    pub value: ArtifactValue,
    pub properties: serde_json::Value,
}

impl CreateArtifactInput {
    pub fn artifact_key(&self) -> String {
        self.value.artifact_key()
    }
}
