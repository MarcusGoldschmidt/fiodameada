use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use surrealdb::types::{RecordId, SurrealValue};

#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[surreal(untagged)]
pub enum JobStatus {
    Queued,
    Running,
    Retrying,
    Completed,
    Dead,
    Cancelled,
    Skipped,
}

#[derive(SurrealValue, Debug, Clone)]
pub struct Job {
    pub id: RecordId,
    pub case_id: RecordId,
    pub topic: String,
    pub kind: String,
    pub status: JobStatus,
    pub payload: serde_json::Value,
    pub attempts: i64,
    pub max_attempts: i64,
    pub worker_id: Option<String>,
    pub leased_until: Option<DateTime<Utc>>,
    pub available_at: DateTime<Utc>,
    pub last_error: Option<String>,
    pub started_at: Option<DateTime<Utc>>,
    pub duration_ms: Option<u64>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct EnqueueJobInput {
    pub case_id: RecordId,
    pub topic: String,
    pub kind: String,
    pub payload: serde_json::Value,
    pub max_attempts: i64,
}
