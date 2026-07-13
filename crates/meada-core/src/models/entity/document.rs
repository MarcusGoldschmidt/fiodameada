use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use surrealdb::types::{RecordId, SurrealValue};

use super::EntityRecord;

#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq)]
#[surreal(untagged)]
pub enum DocumentType {
    Contract,
    Process,
    Letter,
    Invoice,
    Report,
    Other(String),
}

#[derive(SurrealValue, Debug, Clone)]
pub struct Document {
    pub id: RecordId,
    pub case_id: RecordId,
    pub title: String,
    pub doc_type: DocumentType,
    pub date: Option<DateTime<Utc>>,
    pub parties: Vec<RecordId>,
    pub signed_at: Option<DateTime<Utc>>,
    pub extra: serde_json::Value,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl EntityRecord for Document {
    fn table() -> &'static str {
        "document"
    }

    fn id(&self) -> &RecordId {
        &self.id
    }

    fn case_id(&self) -> &RecordId {
        &self.case_id
    }

    fn display_name(&self) -> &str {
        &self.title
    }
}

#[derive(Debug, Clone)]
pub struct CreateDocumentInput {
    pub case_id: RecordId,
    pub title: String,
    pub doc_type: DocumentType,
    pub date: Option<DateTime<Utc>>,
    pub parties: Vec<RecordId>,
    pub signed_at: Option<DateTime<Utc>>,
    pub extra: serde_json::Value,
    pub metadata: serde_json::Value,
}

#[derive(Debug, Clone)]
pub struct UpdateDocumentInput {
    pub title: Option<String>,
    pub doc_type: Option<DocumentType>,
    pub date: Option<DateTime<Utc>>,
    pub parties: Option<Vec<RecordId>>,
    pub signed_at: Option<DateTime<Utc>>,
    pub extra: Option<serde_json::Value>,
    pub metadata: Option<serde_json::Value>,
}
