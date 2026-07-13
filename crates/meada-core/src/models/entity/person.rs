use chrono::{DateTime, Utc};
use surrealdb::types::{RecordId, SurrealValue};

use super::EntityRecord;

#[derive(SurrealValue, Debug, Clone)]
pub struct Person {
    pub id: RecordId,
    pub case_id: RecordId,
    pub name: String,
    pub aliases: Vec<String>,
    pub identifiers: serde_json::Value,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl EntityRecord for Person {
    fn table() -> &'static str {
        "person"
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
pub struct CreatePersonInput {
    pub case_id: RecordId,
    pub name: String,
    pub aliases: Vec<String>,
    pub identifiers: serde_json::Value,
    pub metadata: serde_json::Value,
}
