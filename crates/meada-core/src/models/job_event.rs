use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use surrealdb::types::{RecordId, SurrealValue};

#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[surreal(untagged)]
pub enum JobEventKind {
    Queued,
    Claimed,
    Completed,
    Failed,
    RetryScheduled,
    LeaseExpired,
    Dead,
    Skipped,
    Requeued,
}

#[derive(SurrealValue, Debug, Clone)]
pub struct JobEvent {
    pub id: RecordId,
    pub case_id: RecordId,
    pub job_id: RecordId,
    pub event: JobEventKind,
    pub payload: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct JobEventInput {
    pub case_id: RecordId,
    pub job_id: RecordId,
    pub event: JobEventKind,
    pub payload: serde_json::Value,
}
