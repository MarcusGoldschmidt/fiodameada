use chrono::{DateTime, Utc};
use surrealdb::types::{RecordId, SurrealValue};

use super::EntityRecord;

#[derive(SurrealValue, Debug, Clone)]
pub struct Event {
    pub id: RecordId,
    pub case_id: RecordId,
    pub title: String,
    pub occurred_at: Option<DateTime<Utc>>,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl EntityRecord for Event {
    fn table() -> &'static str {
        "event"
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
pub struct CreateEventInput {
    pub case_id: RecordId,
    pub title: String,
    pub occurred_at: Option<DateTime<Utc>>,
    pub metadata: serde_json::Value,
}
