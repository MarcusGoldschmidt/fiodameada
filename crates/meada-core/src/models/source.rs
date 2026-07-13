use chrono::{DateTime, Utc};
use surrealdb::types::{RecordId, SurrealValue};

use crate::models::source_config::SourceConfig;

#[derive(SurrealValue, Debug, Clone)]
pub struct Source {
    pub id: RecordId,
    pub case_id: RecordId,
    pub name: String,
    pub config: SourceConfig,
    pub enabled: bool,
    pub schedule: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct CreateSourceInput {
    pub case_id: RecordId,
    pub name: String,
    pub config: SourceConfig,
    pub enabled: bool,
    pub schedule: Option<String>,
}

#[derive(Debug, Clone)]
pub struct UpdateSourceInput {
    pub name: Option<String>,
    pub config: Option<SourceConfig>,
    pub enabled: Option<bool>,
    pub schedule: Option<String>,
}
