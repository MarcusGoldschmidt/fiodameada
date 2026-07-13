use chrono::{DateTime, Utc};
use surrealdb::types::{RecordId, SurrealValue};

use super::EntityRecord;

#[derive(SurrealValue, Debug, Clone)]
pub struct Role {
    pub id: RecordId,
    pub case_id: RecordId,
    pub title: String,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl EntityRecord for Role {
    fn table() -> &'static str {
        "role"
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
pub struct CreateRoleInput {
    pub case_id: RecordId,
    pub title: String,
    pub metadata: serde_json::Value,
}
