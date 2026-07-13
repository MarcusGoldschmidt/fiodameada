use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Dados fornecidos pelo extractor ao criar uma evidência derivada.
///
/// `source_key` final é montado pelo runtime: `{parent.source_key}::{id}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DerivedEvidenceSpec {
    pub id: String,
    pub content_type: Option<String>,
    pub properties: serde_json::Value,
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
