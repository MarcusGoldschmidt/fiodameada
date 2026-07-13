use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub use meada_core::{ArtifactGroup, ArtifactValue, MetadataTagEntry, MetadataValue, RegexMatchEntry, RegexMatchesValue};

/// Artefato produzido por um extractor a partir de uma evidência.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Artifact {
    pub id: String,
    pub artifact_key: String,
    pub artifact_group: ArtifactGroup,
    pub value: ArtifactValue,
    pub content_type: Option<String>,
    pub size: u64,
    pub content: ArtifactContent,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ArtifactContent {
    /// Payload pequeno — mantido em RAM.
    Inline { data: bytes::Bytes },

    /// Arquivo temporário criado nesta sessão do extractor.
    /// `path` é relativo ao root do temp dir da sessão.
    StoredTemp { path: String },

    /// Conteúdo estruturado pequeno — sem blob.
    Json,
}

/// Dados fornecidos pelo extractor ao criar um artefato.
///
/// `size`, `content` e `created_at` são preenchidos pela
/// [`crate::ExtractorSession`], que decide entre inline e arquivo temporário.
#[derive(Debug, Clone, PartialEq)]
pub struct ArtifactSpec {
    pub id: String,
    pub artifact_group: ArtifactGroup,
    pub value: ArtifactValue,
    pub content_type: Option<String>,
}

impl ArtifactSpec {
    pub fn artifact_key(&self) -> String {
        self.value.artifact_key()
    }
}
