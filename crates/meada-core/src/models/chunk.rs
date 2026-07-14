use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use surrealdb::types::{RecordId, SurrealValue};

use crate::models::common::TextSpan;

/// Origem do texto chunkado. Serializado como string no SurrealDB.
#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash)]
pub enum ChunkSourceKind {
    #[serde(rename = "evidence_body")]
    EvidenceBody,
    #[serde(rename = "artifact:office")]
    ArtifactOffice,
    #[serde(rename = "artifact:spreadsheet")]
    ArtifactSpreadsheet,
    #[serde(rename = "artifact:html")]
    ArtifactHtml,
    #[serde(rename = "artifact:regex")]
    ArtifactRegex,
}

impl ChunkSourceKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::EvidenceBody => "evidence_body",
            Self::ArtifactOffice => "artifact:office",
            Self::ArtifactSpreadsheet => "artifact:spreadsheet",
            Self::ArtifactHtml => "artifact:html",
            Self::ArtifactRegex => "artifact:regex",
        }
    }
}

/// Registro persistido — 1:1 com a tabela `chunk`.
#[derive(SurrealValue, Debug, Clone)]
pub struct Chunk {
    pub id: RecordId,
    pub case_id: RecordId,
    pub evidence_id: RecordId,
    pub artifact_id: Option<RecordId>,
    pub chunk_index: u32,
    pub text: String,
    pub span_start: u32,
    pub span_end: u32,
    pub source_kind: String,
    pub content_hash: String,
    pub embedding: Option<Vec<f32>>,
    pub embedding_model: Option<String>,
    pub search_text: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Chunk {
    pub fn span(&self) -> TextSpan {
        TextSpan {
            start: self.span_start,
            end: self.span_end,
            text: self.text.clone(),
        }
    }
}

/// DTO para upsert a partir do worker `index_embeddings`.
#[derive(Debug, Clone)]
pub struct CreateChunkInput {
    pub case_id: RecordId,
    pub evidence_id: RecordId,
    pub artifact_id: Option<RecordId>,
    pub chunk_index: u32,
    pub text: String,
    pub span_start: u32,
    pub span_end: u32,
    pub source_kind: ChunkSourceKind,
    pub content_hash: String,
    pub embedding: Option<Vec<f32>>,
    pub embedding_model: Option<String>,
}

impl CreateChunkInput {
    pub fn search_text(&self) -> String {
        self.text.clone()
    }
}

/// Lote de chunks produzido por uma execução de indexação.
#[derive(Debug, Clone)]
pub struct UpsertChunksInput {
    pub case_id: RecordId,
    pub evidence_id: RecordId,
    pub artifact_id: Option<RecordId>,
    pub chunks: Vec<CreateChunkInput>,
}
