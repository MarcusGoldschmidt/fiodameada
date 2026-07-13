use chrono::{DateTime, Utc};
use surrealdb::types::{RecordId, SurrealValue};

#[derive(SurrealValue, Debug, Clone)]
pub struct Case {
    pub id: RecordId,
    pub name: String,
    pub description: Option<String>,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct CreateCaseInput {
    pub name: String,
    pub description: Option<String>,
    pub metadata: serde_json::Value,
}

#[derive(Debug, Clone)]
pub struct UpdateCaseInput {
    pub name: Option<String>,
    pub description: Option<String>,
    pub metadata: Option<serde_json::Value>,
}
