use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use surrealdb::types::{RecordId, RecordIdKey, SurrealValue};
use uuid::Uuid;

use super::{ChatMessageRole, ChunkHitView, EntityType, GraphContextHit, InvestigationToolCall};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LlmCallKind {
    ExtractEntities,
    ExtractRelations,
    InvestigateRound,
    Ask,
    Chat,
    CommunitySummary,
}

impl LlmCallKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ExtractEntities => "extract_entities",
            Self::ExtractRelations => "extract_relations",
            Self::InvestigateRound => "investigate_round",
            Self::Ask => "ask",
            Self::Chat => "chat",
            Self::CommunitySummary => "community_summary",
        }
    }

    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "extract_entities" => Some(Self::ExtractEntities),
            "extract_relations" => Some(Self::ExtractRelations),
            "investigate_round" => Some(Self::InvestigateRound),
            "ask" => Some(Self::Ask),
            "chat" => Some(Self::Chat),
            "community_summary" => Some(Self::CommunitySummary),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmEntityRef {
    pub ref_id: String,
    pub entity_type: EntityType,
    pub display_name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LlmCallContext {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hits: Vec<ChunkHitView>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub graph_context: Vec<GraphContextHit>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<LlmHistoryTurn>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed_context: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub static_entities_summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub static_relations_summary: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entity_refs: Vec<LlmEntityRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call: Option<InvestigationToolCall>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmHistoryTurn {
    pub role: ChatMessageRole,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmCallDraft {
    pub provider: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    pub prompt: String,
    pub raw_response: String,
    pub parsed_output: Value,
    pub duration_ms: u64,
}

#[derive(Debug)]
pub struct LlmResult<T> {
    pub value: Result<T, anyhow::Error>,
    pub call: Option<LlmCallDraft>,
}

impl<T: Clone> Clone for LlmResult<T> {
    fn clone(&self) -> Self {
        let value = match &self.value {
            Ok(value) => Ok(value.clone()),
            Err(error) => Err(anyhow::anyhow!("{error}")),
        };
        Self {
            value,
            call: self.call.clone(),
        }
    }
}

impl<T> LlmResult<T> {
    pub fn ok(value: T, call: LlmCallDraft) -> Self {
        Self {
            value: Ok(value),
            call: Some(call),
        }
    }

    pub fn err(error: anyhow::Error, call: Option<LlmCallDraft>) -> Self {
        Self {
            value: Err(error),
            call,
        }
    }
}

/// Correlation scope for a logical LLM operation (one or more calls).
#[derive(Debug, Clone)]
pub struct LlmTraceScope {
    pub trace_id: String,
    pub root_call_id: Option<RecordId>,
    pub next_seq: u32,
}

impl LlmTraceScope {
    pub fn new() -> Self {
        Self {
            trace_id: Uuid::new_v4().to_string(),
            root_call_id: None,
            next_seq: 0,
        }
    }

    pub fn take_seq(&mut self) -> u32 {
        let seq = self.next_seq;
        self.next_seq += 1;
        seq
    }

    pub fn set_root(&mut self, call_id: RecordId) {
        if self.root_call_id.is_none() {
            self.root_call_id = Some(call_id);
        }
    }
}

impl Default for LlmTraceScope {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateLlmCallInput {
    pub case_id: RecordId,
    pub kind: LlmCallKind,
    pub provider: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    pub prompt: String,
    pub raw_response: String,
    pub parsed_output: Value,
    pub context: LlmCallContext,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub trace_id: String,
    pub seq: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_call_id: Option<RecordId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_call_id: Option<RecordId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_id: Option<RecordId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_id: Option<RecordId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence_id: Option<RecordId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat_message_id: Option<RecordId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub community_id: Option<RecordId>,
}

#[derive(SurrealValue, Debug, Clone)]
pub struct LlmCall {
    pub id: RecordId,
    pub case_id: RecordId,
    pub kind: String,
    pub provider: String,
    pub model: String,
    pub temperature: Option<f64>,
    pub prompt: String,
    pub raw_response: String,
    pub parsed_output: Value,
    pub context: Value,
    pub duration_ms: Option<i64>,
    pub error: Option<String>,
    pub trace_id: String,
    pub seq: i64,
    pub round: Option<i64>,
    pub parent_call_id: Option<RecordId>,
    pub root_call_id: Option<RecordId>,
    pub job_id: Option<RecordId>,
    pub artifact_id: Option<RecordId>,
    pub evidence_id: Option<RecordId>,
    pub chat_message_id: Option<RecordId>,
    pub community_id: Option<RecordId>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LlmCallFilter {
    pub case_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trace_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat_message_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_error: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LlmTraceFilter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_error: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmCallView {
    pub id: String,
    pub case_id: String,
    pub kind: String,
    pub provider: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_response: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_preview: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_preview: Option<String>,
    pub parsed_output: Value,
    pub context: LlmCallContext,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub trace_id: String,
    pub seq: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_call_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_call_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat_message_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub community_id: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmTraceSummary {
    pub trace_id: String,
    pub case_id: String,
    pub root_kind: String,
    pub call_count: u32,
    pub model: String,
    pub provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat_message_id: Option<String>,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    pub had_error: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmTraceView {
    #[serde(flatten)]
    pub summary: LlmTraceSummary,
    pub calls: Vec<LlmCallView>,
}

const PREVIEW_LEN: usize = 200;

pub fn preview_text(text: &str) -> String {
    text.chars().take(PREVIEW_LEN).collect()
}

pub fn llm_call_to_view(call: &LlmCall, summary: bool) -> LlmCallView {
    let context =
        serde_json::from_value::<LlmCallContext>(call.context.clone()).unwrap_or_default();
    let (prompt, raw_response, prompt_preview, response_preview) = if summary {
        (
            None,
            None,
            Some(preview_text(&call.prompt)),
            Some(preview_text(&call.raw_response)),
        )
    } else {
        (
            Some(call.prompt.clone()),
            Some(call.raw_response.clone()),
            None,
            None,
        )
    };

    LlmCallView {
        id: record_id_key(&call.id),
        case_id: record_id_key(&call.case_id),
        kind: call.kind.clone(),
        provider: call.provider.clone(),
        model: call.model.clone(),
        temperature: call.temperature,
        prompt,
        raw_response,
        prompt_preview,
        response_preview,
        parsed_output: call.parsed_output.clone(),
        context,
        duration_ms: call.duration_ms.map(|v| v as u64),
        error: call.error.clone(),
        trace_id: call.trace_id.clone(),
        seq: call.seq as u32,
        round: call.round.map(|v| v as u32),
        parent_call_id: call.parent_call_id.as_ref().map(record_id_key),
        root_call_id: call.root_call_id.as_ref().map(record_id_key),
        job_id: call.job_id.as_ref().map(record_id_key),
        artifact_id: call.artifact_id.as_ref().map(record_id_key),
        evidence_id: call.evidence_id.as_ref().map(record_id_key),
        chat_message_id: call.chat_message_id.as_ref().map(record_id_key),
        community_id: call.community_id.as_ref().map(record_id_key),
        created_at: call.created_at,
    }
}

fn record_id_key(id: &RecordId) -> String {
    let key = match &id.key {
        RecordIdKey::String(value) => value.clone(),
        RecordIdKey::Uuid(value) => value.to_string(),
        RecordIdKey::Number(value) => value.to_string(),
        _ => return format!("{}:{:?}", id.table, id.key),
    };
    format!("{}:{}", id.table, key)
}
