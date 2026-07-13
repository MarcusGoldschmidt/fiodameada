use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use surrealdb::types::{RecordId, SurrealValue};

use crate::config::SessionEventLevel;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionEvent {
    pub level: SessionEventLevel,
    pub message: String,
    pub properties: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(SurrealValue, Debug, Clone)]
pub struct SessionEventRecord {
    pub id: RecordId,
    pub case_id: RecordId,
    pub loader_pagination_id: Option<RecordId>,
    pub extractor_run_id: Option<RecordId>,
    pub level: SessionEventLevel,
    pub message: String,
    pub properties: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct SessionEventInput {
    pub case_id: RecordId,
    pub loader_pagination_id: Option<RecordId>,
    pub extractor_run_id: Option<RecordId>,
    pub level: SessionEventLevel,
    pub message: String,
    pub properties: serde_json::Value,
    pub created_at: DateTime<Utc>,
}
