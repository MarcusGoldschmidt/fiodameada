use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use surrealdb::types::{RecordId, SurrealValue};

use crate::models::review::ReviewStatus;

#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[surreal(untagged)]
pub enum RelationKind {
    WorksAt,
    Owns,
    Mentions,
    AppearsIn,
    PartyTo,
    HasValue,
    Involves,
    LocatedAt,
    RelatedTo,
}

#[derive(SurrealValue, Debug, Clone)]
pub struct Relation {
    pub id: RecordId,
    pub case_id: RecordId,
    pub kind: RelationKind,
    pub from_id: RecordId,
    pub to_id: RecordId,
    pub evidence_ids: Vec<RecordId>,
    pub mention_ids: Vec<RecordId>,
    pub confidence: f64,
    pub review_status: ReviewStatus,
    pub justification: Option<String>,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct CreateRelationInput {
    pub case_id: RecordId,
    pub kind: RelationKind,
    pub from_id: RecordId,
    pub to_id: RecordId,
    pub evidence_ids: Vec<RecordId>,
    pub mention_ids: Vec<RecordId>,
    pub confidence: f64,
    pub review_status: ReviewStatus,
    pub justification: Option<String>,
    pub metadata: serde_json::Value,
}

#[derive(Debug, Clone)]
pub struct UpdateRelationInput {
    pub review_status: Option<ReviewStatus>,
    pub justification: Option<String>,
    pub metadata: Option<serde_json::Value>,
}
