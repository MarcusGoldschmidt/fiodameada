use chrono::{DateTime, Utc};
use surrealdb::types::{RecordId, SurrealValue};

use crate::models::common::TextSpan;

#[derive(SurrealValue, Debug, Clone)]
pub struct Mention {
    pub id: RecordId,
    pub case_id: RecordId,
    pub entity_id: RecordId,
    pub evidence_id: Option<RecordId>,
    pub root_evidence_id: Option<RecordId>,
    pub artifact_id: Option<RecordId>,
    pub span_start: Option<u32>,
    pub span_end: Option<u32>,
    pub span_text: Option<String>,
    pub confidence: Option<f64>,
    pub extractor: String,
    pub created_at: DateTime<Utc>,
}

impl Mention {
    pub fn span(&self) -> Option<TextSpan> {
        Some(TextSpan {
            start: self.span_start?,
            end: self.span_end?,
            text: self.span_text.clone()?,
        })
    }
}

#[derive(Debug, Clone)]
pub struct CreateMentionInput {
    pub case_id: RecordId,
    pub entity_id: RecordId,
    pub evidence_id: Option<RecordId>,
    pub artifact_id: Option<RecordId>,
    pub span: Option<TextSpan>,
    pub confidence: Option<f64>,
    pub extractor: String,
}
