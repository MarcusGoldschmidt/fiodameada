use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Categoria do item dentro do loader que o produziu.
///
/// Grupo lógico para filtro e roteamento downstream (ex: "ATAS", "CARTAS").
/// O escopo é local ao loader: dois loaders podem usar o mesmo nome de grupo
/// sem conflito, pois o filtro sempre considera `Loader::kind` junto.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ItemGroup(pub String);

impl ItemGroup {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Recurso coletado por um loader, do qual dados serão extraídos futuramente.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub item_group: ItemGroup,
    pub source_key: String,
    pub content_type: Option<String>,
    pub size: u64,
    pub content: ItemContent,
    pub properties: serde_json::Value,
    pub collected_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ItemContent {
    /// Payload pequeno — mantido em RAM.
    Inline { data: bytes::Bytes },

    /// Arquivo temporário criado nesta sessão do loader.
    /// `path` é relativo ao root do temp dir da sessão.
    StoredTemp { path: String },

    /// Conteúdo permanece no filesystem de origem; não copiar para blob storage.
    Referenced { path: String },
}

/// Dados fornecidos pelo loader ao criar um item.
///
/// `content`, `size` e `collected_at` são preenchidos pela
/// [`crate::LoaderSession`], que decide entre inline e arquivo temporário.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemSpec {
    pub id: String,
    pub item_group: ItemGroup,
    pub source_key: String,
    pub content_type: Option<String>,
    pub properties: serde_json::Value,
}
