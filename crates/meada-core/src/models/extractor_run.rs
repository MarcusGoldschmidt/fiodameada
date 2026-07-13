use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use surrealdb::types::{RecordId, SurrealValue};

use crate::models::extractor_kind::ExtractorKind;

#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[surreal(untagged)]
pub enum ExtractorRunStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Skipped,
}

#[derive(SurrealValue, Debug, Clone)]
pub struct ExtractorRun {
    pub id: RecordId,
    pub case_id: RecordId,
    pub evidence_id: RecordId,
    pub extractor_kind: String,
    pub job_id: Option<RecordId>,
    pub status: ExtractorRunStatus,
    pub artifacts_count: u64,
    pub metrics_duration_ms: u64,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub error: Option<String>,
    pub error_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct UpsertExtractorRunInput {
    pub case_id: RecordId,
    pub evidence_id: RecordId,
    pub extractor_kind: ExtractorKind,
}

#[derive(Debug, Clone)]
pub struct StartExtractorRunInput {
    pub extractor_run_id: RecordId,
    pub job_id: Option<RecordId>,
}

#[derive(Debug, Clone)]
pub struct CompleteExtractorRunInput {
    pub extractor_run_id: RecordId,
    pub artifacts_count: u64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone)]
pub struct FailExtractorRunInput {
    pub extractor_run_id: RecordId,
    pub error: String,
}

#[derive(Debug, Clone)]
pub struct RecordExtractorRunErrorInput {
    pub extractor_run_id: RecordId,
    pub error: String,
}

#[derive(Debug, Clone)]
pub struct SkipExtractorRunInput {
    pub extractor_run_id: RecordId,
    pub error: String,
}
