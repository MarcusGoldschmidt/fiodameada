use chrono::{DateTime, Utc};
use surrealdb::types::{RecordId, SurrealValue};

use crate::models::common::TextSpan;

#[derive(SurrealValue, Debug, Clone)]
pub struct Mention {
    pub id: RecordId,
    pub case_id: RecordId,
    pub entity_id: RecordId,
    pub evidence_id: Option<RecordId>,
    pub artifact_id: Option<RecordId>,
    pub span_start: u32,
    pub span_end: u32,
    pub span_text: String,
    pub confidence: f64,
    pub extractor: String,
    pub created_at: DateTime<Utc>,
}

impl Mention {
    pub fn span(&self) -> TextSpan {
        TextSpan {
            start: self.span_start,
            end: self.span_end,
            text: self.span_text.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct CreateMentionInput {
    pub case_id: RecordId,
    pub entity_id: RecordId,
    pub evidence_id: Option<RecordId>,
    pub artifact_id: Option<RecordId>,
    pub span: TextSpan,
    pub confidence: f64,
    pub extractor: String,
}
