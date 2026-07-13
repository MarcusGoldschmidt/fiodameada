use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use surrealdb::types::{RecordId, SurrealValue};

#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[surreal(untagged)]
pub enum LoaderRunStatus {
    Running,
    Completed,
    Failed,
    Cancelled,
}

#[derive(SurrealValue, Debug, Clone)]
pub struct LoaderRun {
    pub id: RecordId,
    pub case_id: RecordId,
    pub source_id: RecordId,
    pub status: LoaderRunStatus,
    pub started_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
    pub error: Option<String>,
    pub error_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct StartLoaderRunInput {
    pub case_id: RecordId,
    pub source_id: RecordId,
}

#[derive(Debug, Clone)]
pub struct CompleteLoaderRunInput {
    pub loader_run_id: RecordId,
}

#[derive(Debug, Clone)]
pub struct FailLoaderRunInput {
    pub loader_run_id: RecordId,
    pub error: String,
}

#[derive(Debug, Clone)]
pub struct CancelLoaderRunInput {
    pub loader_run_id: RecordId,
}
