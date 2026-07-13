use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use surrealdb::types::{RecordId, SurrealValue};

use crate::models::common::LoaderPaginationMetrics;
use crate::models::pagination::Pagination;

#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[surreal(untagged)]
pub enum LoaderPaginationStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Skipped,
}

#[derive(SurrealValue, Debug, Clone)]
pub struct LoaderPagination {
    pub id: RecordId,
    pub case_id: RecordId,
    pub source_id: RecordId,
    pub loader_run_id: RecordId,
    pub job_id: Option<RecordId>,
    pub pagination: Pagination,
    pub pagination_key: String,
    pub pagination_parent_id: Option<String>,
    pub status: LoaderPaginationStatus,
    pub items_count: u64,
    pub pages_count: u64,
    pub metrics_bytes_collected: u64,
    pub metrics_run_count: u64,
    pub metrics_duration_ms: u64,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub error: Option<String>,
    pub error_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl LoaderPagination {
    pub fn metrics(&self) -> LoaderPaginationMetrics {
        LoaderPaginationMetrics {
            bytes_collected: self.metrics_bytes_collected,
            run_count: self.metrics_run_count,
            duration_ms: self.metrics_duration_ms,
        }
    }
}

#[derive(Debug, Clone)]
pub struct UpsertLoaderPaginationInput {
    pub case_id: RecordId,
    pub source_id: RecordId,
    pub loader_run_id: RecordId,
    pub pagination: Pagination,
}

#[derive(Debug, Clone)]
pub struct StartLoaderPaginationInput {
    pub loader_pagination_id: RecordId,
    pub job_id: Option<RecordId>,
}

#[derive(Debug, Clone)]
pub struct CompleteLoaderPaginationInput {
    pub loader_pagination_id: RecordId,
    pub items_count: u64,
    pub pages_count: u64,
    pub metrics: LoaderPaginationMetrics,
}

#[derive(Debug, Clone)]
pub struct FailLoaderPaginationInput {
    pub loader_pagination_id: RecordId,
    pub error: String,
}

#[derive(Debug, Clone)]
pub struct RecordLoaderPaginationErrorInput {
    pub loader_pagination_id: RecordId,
    pub error: String,
}

#[derive(Debug, Clone)]
pub struct SkipLoaderPaginationInput {
    pub loader_pagination_id: RecordId,
    pub error: String,
}
