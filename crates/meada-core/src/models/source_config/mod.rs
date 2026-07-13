use serde::{Deserialize, Serialize};
use surrealdb::types::SurrealValue;

#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "kind")]
pub enum SourceConfig {
    Folder {
        path: String,
        #[serde(default)]
        copy_blobs: bool,
    },
    Runtime {
        script: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        params_file: Option<String>,
        #[serde(default)]
        params: serde_json::Value,
    },
}

impl SourceConfig {
    pub fn loader_kind(&self) -> &'static str {
        match self {
            Self::Folder { .. } => "folder",
            Self::Runtime { .. } => "runtime",
        }
    }

    pub fn folder(path: impl Into<String>) -> Self {
        Self::Folder {
            path: path.into(),
            copy_blobs: false,
        }
    }
}

pub type FolderConfig = FolderSourceConfig;

#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct FolderSourceConfig {
    pub path: String,
}
