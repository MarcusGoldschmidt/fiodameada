use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::{RelationKind, TextSpan};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityType {
    Person,
    Company,
    Organization,
    Document,
    Event,
    Role,
    Location,
    Value,
}

impl EntityType {
    pub fn table(&self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Company => "company",
            Self::Organization => "organization",
            Self::Document => "document",
            Self::Event => "event",
            Self::Role => "role",
            Self::Location => "location",
            Self::Value => "value",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityCandidate {
    pub entity_type: EntityType,
    pub name: String,
    #[serde(default)]
    pub identifiers: HashMap<String, String>,
    pub span: TextSpan,
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityCandidates {
    pub entities: Vec<EntityCandidate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelationCandidate {
    pub kind: RelationKind,
    pub from_ref: String,
    pub to_ref: String,
    pub span: TextSpan,
    pub confidence: f64,
    pub justification: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelationCandidates {
    pub relations: Vec<RelationCandidate>,
}

#[derive(Debug, Clone)]
pub struct ResolvedEntity {
    pub ref_id: String,
    pub entity_id: surrealdb::types::RecordId,
    pub entity_type: EntityType,
    pub display_name: String,
}

#[derive(Debug, Clone)]
pub struct ExtractionHints {
    pub case_id: String,
    pub evidence_id: String,
    pub artifact_id: Option<String>,
}
