use chrono::{DateTime, Utc};
use surrealdb::types::{RecordId, SurrealValue};

use super::EntityRecord;

#[derive(SurrealValue, Debug, Clone)]
pub struct Value {
    pub id: RecordId,
    pub case_id: RecordId,
    pub amount: f64,
    pub currency: String,
    pub date: Option<DateTime<Utc>>,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl EntityRecord for Value {
    fn table() -> &'static str {
        "value"
    }

    fn id(&self) -> &RecordId {
        &self.id
    }

    fn case_id(&self) -> &RecordId {
        &self.case_id
    }

    fn display_name(&self) -> &str {
        &self.currency
    }
}

#[derive(Debug, Clone)]
pub struct CreateValueInput {
    pub case_id: RecordId,
    pub amount: f64,
    pub currency: String,
    pub date: Option<DateTime<Utc>>,
    pub metadata: serde_json::Value,
}
