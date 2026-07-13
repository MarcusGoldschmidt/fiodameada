use serde::{Deserialize, Serialize};

/// Snapshot leve de uma evidência para uso por extractors.
///
/// Contém apenas os campos necessários para extração, sem depender do DB.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidenceInput {
    pub evidence_id: String,
    pub source_key: String,
    pub mime_type: Option<String>,
    pub size: u64,
    pub properties: serde_json::Value,
    pub storage_key: Option<String>,
    pub storage_size: Option<u64>,
    pub storage_content_type: Option<String>,
    pub local_path: Option<String>,
}
