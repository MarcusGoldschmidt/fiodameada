use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use surrealdb::types::{RecordId, SurrealValue};

use super::{RelationKind, ReviewStatus};

#[derive(SurrealValue, Debug, Clone)]
pub struct GraphCommunity {
    pub id: RecordId,
    pub case_id: RecordId,
    pub label: String,
    pub entity_ids: Vec<RecordId>,
    pub relation_ids: Vec<RecordId>,
    pub summary: String,
    pub summary_embedding: Option<Vec<f32>>,
    pub member_count: i64,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertGraphCommunityInput {
    pub case_id: RecordId,
    pub label: String,
    pub entity_ids: Vec<RecordId>,
    pub relation_ids: Vec<RecordId>,
    pub summary: String,
    pub summary_embedding: Option<Vec<f32>>,
    pub member_count: i64,
    pub metadata: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityView {
    pub id: String,
    pub entity_type: String,
    pub display_name: String,
    pub table: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityDetailView {
    pub id: String,
    pub entity_type: String,
    pub display_name: String,
    pub table: String,
    pub data: serde_json::Value,
    pub mentions: Vec<MentionView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MentionView {
    pub id: String,
    pub entity_id: String,
    pub evidence_id: Option<String>,
    pub root_evidence_id: Option<String>,
    pub artifact_id: Option<String>,
    pub span_text: Option<String>,
    pub confidence: Option<f64>,
    pub extractor: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelationView {
    pub id: String,
    pub kind: RelationKind,
    pub from_id: String,
    pub to_id: String,
    pub evidence_ids: Vec<String>,
    pub mention_ids: Vec<String>,
    pub confidence: f64,
    pub review_status: ReviewStatus,
    pub justification: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubgraphNodeView {
    pub id: String,
    pub entity_type: String,
    pub display_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubgraphEdgeView {
    pub id: String,
    pub kind: RelationKind,
    pub from_id: String,
    pub to_id: String,
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubgraphView {
    pub nodes: Vec<SubgraphNodeView>,
    pub edges: Vec<SubgraphEdgeView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommunityView {
    pub id: String,
    pub label: String,
    pub summary: String,
    pub member_count: i64,
    pub entity_ids: Vec<String>,
    pub relation_ids: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ListRelationsFilter {
    pub kind: Option<RelationKind>,
    pub review_status: Option<ReviewStatus>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphContextKind {
    Fact,
    Community,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphContextHit {
    pub score: f64,
    pub kind: GraphContextKind,
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entity_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub relation_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub community_id: Option<String>,
}
