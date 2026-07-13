use chrono::{DateTime, Utc};
use surrealdb::types::{RecordId, SurrealValue};

use super::EntityRecord;

#[derive(SurrealValue, Debug, Clone)]
pub struct Location {
    pub id: RecordId,
    pub case_id: RecordId,
    pub name: String,
    pub geo: Option<serde_json::Value>,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl EntityRecord for Location {
    fn table() -> &'static str {
        "location"
    }

    fn id(&self) -> &RecordId {
        &self.id
    }

    fn case_id(&self) -> &RecordId {
        &self.case_id
    }

    fn display_name(&self) -> &str {
        &self.name
    }
}

#[derive(Debug, Clone)]
pub struct CreateLocationInput {
    pub case_id: RecordId,
    pub name: String,
    pub geo: Option<serde_json::Value>,
    pub metadata: serde_json::Value,
}
