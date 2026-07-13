use chrono::{DateTime, Utc};
use meada_core::merge_primary_skip_handlers;
use serde::{Deserialize, Serialize};

/// Dados fornecidos pelo extractor ao criar uma evidência derivada.
///
/// `source_key` final é montado pelo runtime: `{parent.source_key}::{id}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DerivedEvidenceSpec {
    pub id: String,
    pub content_type: Option<String>,
    pub properties: serde_json::Value,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skip_primary_handlers: Vec<String>,
}

/// Monta `properties` persistidas, incluindo `primary_skip_handlers` quando definido.
pub fn derived_evidence_properties(spec: &DerivedEvidenceSpec) -> serde_json::Value {
    let mut properties = spec.properties.clone();
    merge_primary_skip_handlers(&mut properties, &spec.skip_primary_handlers);
    properties
}

/// Evidência derivada produzida por um extractor a partir de uma evidência pai.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DerivedEvidence {
    pub id: String,
    pub source_key: String,
    pub content_type: Option<String>,
    pub size: u64,
    pub content: DerivedEvidenceContent,
    pub properties: serde_json::Value,
    pub collected_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DerivedEvidenceContent {
    /// Payload pequeno — mantido em RAM.
    Inline { data: bytes::Bytes },

    /// Arquivo temporário criado nesta sessão do extractor.
    StoredTemp { path: String },
}
