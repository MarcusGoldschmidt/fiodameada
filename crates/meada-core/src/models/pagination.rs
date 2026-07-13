use serde::{Deserialize, Serialize};
use surrealdb::types::SurrealValue;

#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Pagination {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    pub kind: PaginationKind,
}

#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "type")]
pub enum PaginationKind {
    None,
    Page { page: i32, per_page: i32 },
    Cursor { cursor: String },
    Struct { value: serde_json::Value },
    IntCursor { cursor: i64 },
    FloatCursor { cursor: f32 },
    CursorJson { json: String },
}

impl Pagination {
    pub fn new(key: impl Into<String>, kind: PaginationKind) -> Self {
        Self {
            key: key.into(),
            parent_id: None,
            kind,
        }
    }

    pub fn child(&self, key: impl Into<String>, kind: PaginationKind) -> Pagination {
        Pagination {
            key: key.into(),
            parent_id: Some(self.key.clone()),
            kind,
        }
    }

    pub fn fist_pagination(&self) -> bool {
        self.kind == PaginationKind::None
    }

    /// Chave estável usada em `loader_pagination.pagination_key`.
    pub fn storage_key(&self) -> String {
        match &self.kind {
            PaginationKind::Cursor { cursor } if !cursor.is_empty() => {
                format!("{}:{}", self.key, cursor)
            }
            PaginationKind::Page { page, .. } => format!("{}:page:{page}", self.key),
            PaginationKind::IntCursor { cursor } => format!("{}:int:{cursor}", self.key),
            PaginationKind::FloatCursor { cursor } => format!("{}:float:{cursor}", self.key),
            PaginationKind::CursorJson { json } => format!("{}:json:{json}", self.key),
            PaginationKind::Struct { value } => {
                format!("{}:struct:{}", self.key, value)
            }
            _ => self.key.clone(),
        }
    }
}
