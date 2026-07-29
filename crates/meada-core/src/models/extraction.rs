use std::collections::HashMap;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use super::{ChunkHitView, RelationKind, TextSpan};

fn deserialize_optional_span<'de, D>(deserializer: D) -> Result<Option<TextSpan>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<Value>::deserialize(deserializer)?;
    Ok(value.and_then(|value| serde_json::from_value(value).ok()))
}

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
    #[serde(default, deserialize_with = "deserialize_optional_span")]
    pub span: Option<TextSpan>,
    #[serde(default)]
    pub confidence: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityCandidates {
    pub entities: Vec<EntityCandidate>,
}

/// Parses LLM entity JSON, dropping candidates without confidence.
pub fn parse_llm_entity_candidates(raw: &str) -> anyhow::Result<EntityCandidates> {
    let mut parsed: EntityCandidates = serde_json::from_str(raw)?;
    parsed
        .entities
        .retain(|candidate| candidate.confidence.is_some());
    Ok(parsed)
}

#[cfg(test)]
mod extraction_tests {
    use super::*;

    #[test]
    fn parse_llm_entity_candidates_keeps_entity_with_confidence_and_invalid_span() {
        let raw = r#"{"entities":[{
            "entity_type":"person",
            "name":"Alice",
            "span":"not-an-object",
            "confidence":0.8
        }]}"#;
        let parsed = parse_llm_entity_candidates(raw).unwrap();
        assert_eq!(parsed.entities.len(), 1);
        assert!(parsed.entities[0].span.is_none());
        assert_eq!(parsed.entities[0].confidence, Some(0.8));
    }

    #[test]
    fn parse_llm_entity_candidates_drops_entity_without_confidence() {
        let raw = r#"{"entities":[{
            "entity_type":"person",
            "name":"Alice",
            "span":{"start":0,"end":5,"text":"Alice"}
        }]}"#;
        let parsed = parse_llm_entity_candidates(raw).unwrap();
        assert!(parsed.entities.is_empty());
    }

    #[test]
    fn parse_llm_entity_candidates_filters_mixed_confidence() {
        let raw = r#"{"entities":[
            {"entity_type":"person","name":"Alice","confidence":0.9},
            {"entity_type":"company","name":"Acme","confidence":0.7},
            {"entity_type":"person","name":"Bob"}
        ]}"#;
        let parsed = parse_llm_entity_candidates(raw).unwrap();
        assert_eq!(parsed.entities.len(), 2);
        assert_eq!(parsed.entities[0].name, "Alice");
        assert_eq!(parsed.entities[1].name, "Acme");
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelationCandidate {
    pub kind: RelationKind,
    pub from_ref: String,
    pub to_ref: String,
    #[serde(default, deserialize_with = "deserialize_optional_span")]
    pub span: Option<TextSpan>,
    #[serde(default)]
    pub confidence: Option<f64>,
    pub justification: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelationCandidates {
    pub relations: Vec<RelationCandidate>,
}

/// Parses LLM relation JSON, dropping candidates without confidence.
pub fn parse_llm_relation_candidates(raw: &str) -> anyhow::Result<RelationCandidates> {
    let mut parsed: RelationCandidates = serde_json::from_str(raw)?;
    parsed
        .relations
        .retain(|candidate| candidate.confidence.is_some());
    Ok(parsed)
}

#[cfg(test)]
mod relation_extraction_tests {
    use super::*;

    #[test]
    fn parse_llm_relation_candidates_keeps_relation_with_confidence_and_invalid_span() {
        let raw = r#"{"relations":[{
            "kind":"WorksAt",
            "from_ref":"0",
            "to_ref":"1",
            "span":"not-an-object",
            "confidence":0.8,
            "justification":"explicit"
        }]}"#;
        let parsed = parse_llm_relation_candidates(raw).unwrap();
        assert_eq!(parsed.relations.len(), 1);
        assert!(parsed.relations[0].span.is_none());
        assert_eq!(parsed.relations[0].confidence, Some(0.8));
    }

    #[test]
    fn parse_llm_relation_candidates_drops_relation_without_confidence() {
        let raw = r#"{"relations":[{
            "kind":"WorksAt",
            "from_ref":"0",
            "to_ref":"1",
            "span":{"start":0,"end":10,"text":"Alice works"},
            "justification":"explicit"
        }]}"#;
        let parsed = parse_llm_relation_candidates(raw).unwrap();
        assert!(parsed.relations.is_empty());
    }

    #[test]
    fn parse_llm_relation_candidates_filters_mixed_confidence() {
        let raw = r#"{"relations":[
            {"kind":"WorksAt","from_ref":"0","to_ref":"1","confidence":0.9,"justification":"a"},
            {"kind":"Owns","from_ref":"0","to_ref":"2","confidence":0.7,"justification":"b"},
            {"kind":"RelatedTo","from_ref":"1","to_ref":"2","justification":"c"}
        ]}"#;
        let parsed = parse_llm_relation_candidates(raw).unwrap();
        assert_eq!(parsed.relations.len(), 2);
        assert_eq!(parsed.relations[0].from_ref, "0");
        assert_eq!(parsed.relations[1].from_ref, "0");
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedEntity {
    pub ref_id: String,
    pub entity_id: surrealdb::types::RecordId,
    pub entity_type: EntityType,
    pub display_name: String,
}

#[derive(Debug, Clone, Default)]
pub struct ExtractionHints {
    pub case_id: String,
    pub evidence_id: String,
    pub artifact_id: Option<String>,
    /// Summary of entities already extracted statically (for LLM dedup).
    pub static_entities_summary: Option<String>,
    /// Summary of relations already extracted statically (for LLM/investigator dedup).
    pub static_relations_summary: Option<String>,
}

/// Tool names available to the relation investigator agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InvestigationTool {
    RetrieveChunks,
    SearchEvidences,
    GetArtifact,
    GetEvidence,
    ListRelations,
    GetSubgraph,
    ListMentions,
    ListArtifacts,
}

impl InvestigationTool {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RetrieveChunks => "retrieve_chunks",
            Self::SearchEvidences => "search_evidences",
            Self::GetArtifact => "get_artifact",
            Self::GetEvidence => "get_evidence",
            Self::ListRelations => "list_relations",
            Self::GetSubgraph => "get_subgraph",
            Self::ListMentions => "list_mentions",
            Self::ListArtifacts => "list_artifacts",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "retrieve_chunks" => Some(Self::RetrieveChunks),
            "search_evidences" => Some(Self::SearchEvidences),
            "get_artifact" => Some(Self::GetArtifact),
            "get_evidence" => Some(Self::GetEvidence),
            "list_relations" => Some(Self::ListRelations),
            "get_subgraph" => Some(Self::GetSubgraph),
            "list_mentions" => Some(Self::ListMentions),
            "list_artifacts" => Some(Self::ListArtifacts),
            _ => None,
        }
    }
}

/// One step returned by the LLM each investigation round.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum InvestigationStep {
    UseTool {
        reasoning: String,
        tool: String,
        #[serde(default)]
        args: Value,
    },
    Finish {
        reasoning: String,
        #[serde(default)]
        relations: Vec<RelationCandidate>,
    },
}

impl InvestigationStep {
    pub fn reasoning(&self) -> &str {
        match self {
            Self::UseTool { reasoning, .. } | Self::Finish { reasoning, .. } => reasoning,
        }
    }
}

/// A completed tool call recorded in investigation history.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvestigationToolCall {
    pub round: u32,
    pub reasoning: String,
    pub tool: String,
    pub args: Value,
    pub result: Value,
}

/// Accumulated context across investigation rounds.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InvestigationHistory {
    pub seed_context: String,
    pub tool_calls: Vec<InvestigationToolCall>,
    pub reasoning_log: Vec<String>,
}

impl InvestigationHistory {
    pub fn push_tool_call(&mut self, call: InvestigationToolCall) {
        self.reasoning_log
            .push(format!("[round {}] {}", call.round, call.reasoning));
        self.tool_calls.push(call);
    }

    pub fn push_reasoning(&mut self, round: u32, reasoning: &str) {
        self.reasoning_log
            .push(format!("[round {round}] {reasoning}"));
    }
}

/// Audit trail persisted on created relations (mirrors AskToolingView shape).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelationInvestigationView {
    pub rounds: u32,
    pub model: String,
    pub reasoning: String,
    pub tool_calls: Vec<InvestigationToolCall>,
    #[serde(default)]
    pub hits: Vec<ChunkHitView>,
}
