use crate::DB;
use crate::query::{take_one, take_vec};
use anyhow::Context;
use meada_core::{
    CreateLlmCallInput, LlmCall, LlmCallFilter, LlmCallKind, LlmTraceFilter, LlmTraceSummary,
    LlmTraceView, llm_call_to_view,
};
use surrealdb::types::{RecordId, object};
use uuid::Uuid;

fn parse_optional_record_id(value: &Option<String>) -> Option<RecordId> {
    value
        .as_ref()
        .and_then(|id| RecordId::parse_simple(id).ok())
}

#[tracing::instrument(skip(db, input))]
pub async fn create_llm_call(db: &DB, input: CreateLlmCallInput) -> anyhow::Result<LlmCall> {
    let id = RecordId::new("llm_call", Uuid::new_v4().to_string());
    let context = serde_json::to_value(&input.context).unwrap_or_default();

    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                kind = $kind,
                provider = $provider,
                model = $model,
                temperature = $temperature,
                prompt = $prompt,
                raw_response = $raw_response,
                parsed_output = $parsed_output,
                context = $context,
                duration_ms = $duration_ms,
                error = $error,
                trace_id = $trace_id,
                seq = $seq,
                round = $round,
                parent_call_id = $parent_call_id,
                root_call_id = $root_call_id,
                job_id = $job_id,
                artifact_id = $artifact_id,
                evidence_id = $evidence_id,
                chat_message_id = $chat_message_id,
                community_id = $community_id,
                created_at = time::now()",
        )
        .bind(object! {
            id: id.clone(),
            case_id: input.case_id,
            kind: input.kind.as_str(),
            provider: input.provider,
            model: input.model,
            temperature: input.temperature,
            prompt: input.prompt,
            raw_response: input.raw_response,
            parsed_output: input.parsed_output,
            context: context,
            duration_ms: input.duration_ms.map(|v| v as i64),
            error: input.error,
            trace_id: input.trace_id,
            seq: input.seq as i64,
            round: input.round.map(|v| v as i64),
            parent_call_id: input.parent_call_id,
            root_call_id: input.root_call_id,
            job_id: input.job_id,
            artifact_id: input.artifact_id,
            evidence_id: input.evidence_id,
            chat_message_id: input.chat_message_id,
            community_id: input.community_id,
        })
        .await
        .context("failed to create llm call")?;

    take_one(&mut response, "llm call creation returned no record")
}

#[tracing::instrument(skip(db))]
pub async fn get_llm_call(db: &DB, id: &RecordId) -> anyhow::Result<Option<LlmCall>> {
    let mut response = db
        .query("SELECT * FROM $id")
        .bind(object! { id: id.clone() })
        .await
        .context("failed to get llm call")?;

    take_one(&mut response, "llm call lookup")
}

#[tracing::instrument(skip(db, filter))]
pub async fn list_llm_calls(db: &DB, filter: &LlmCallFilter) -> anyhow::Result<Vec<LlmCall>> {
    let limit = filter.limit.unwrap_or(100);
    let offset = filter.offset.unwrap_or(0);

    let mut conditions = Vec::new();
    if filter.case_id.is_some() {
        conditions.push("case_id = $case_id".to_string());
    }
    if filter.trace_id.is_some() {
        conditions.push("trace_id = $trace_id".to_string());
    }
    if filter.kind.is_some() {
        conditions.push("kind = $kind".to_string());
    }
    if filter.model.is_some() {
        conditions.push("model = $model".to_string());
    }
    if filter.provider.is_some() {
        conditions.push("provider = $provider".to_string());
    }
    if filter.job_id.is_some() {
        conditions.push("job_id = $job_id".to_string());
    }
    if filter.artifact_id.is_some() {
        conditions.push("artifact_id = $artifact_id".to_string());
    }
    if filter.evidence_id.is_some() {
        conditions.push("evidence_id = $evidence_id".to_string());
    }
    if filter.chat_message_id.is_some() {
        conditions.push("chat_message_id = $chat_message_id".to_string());
    }
    if filter.has_error == Some(true) {
        conditions.push("error != NONE".to_string());
    } else if filter.has_error == Some(false) {
        conditions.push("error = NONE".to_string());
    }
    if filter.since.is_some() {
        conditions.push("created_at >= $since".to_string());
    }
    if filter.until.is_some() {
        conditions.push("created_at <= $until".to_string());
    }

    let where_clause = if conditions.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", conditions.join(" AND "))
    };

    let query = format!(
        "SELECT * FROM llm_call {where_clause} ORDER BY created_at DESC LIMIT $limit START $offset"
    );

    let mut response = db
        .query(&query)
        .bind(object! {
            case_id: parse_optional_record_id(&filter.case_id),
            trace_id: filter.trace_id.clone(),
            kind: filter.kind.clone(),
            model: filter.model.clone(),
            provider: filter.provider.clone(),
            job_id: parse_optional_record_id(&filter.job_id),
            artifact_id: parse_optional_record_id(&filter.artifact_id),
            evidence_id: parse_optional_record_id(&filter.evidence_id),
            chat_message_id: parse_optional_record_id(&filter.chat_message_id),
            since: filter.since,
            until: filter.until,
            limit: limit,
            offset: offset,
        })
        .await
        .context("failed to list llm calls")?;

    take_vec(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn list_calls_by_trace(db: &DB, trace_id: &str) -> anyhow::Result<Vec<LlmCall>> {
    let mut response = db
        .query(
            "SELECT * FROM llm_call WHERE trace_id = $trace_id ORDER BY seq ASC, created_at ASC",
        )
        .bind(object! { trace_id: trace_id.to_string() })
        .await
        .context("failed to list llm calls by trace")?;

    take_vec(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn get_llm_trace(db: &DB, trace_id: &str) -> anyhow::Result<Option<LlmTraceView>> {
    let calls = list_calls_by_trace(db, trace_id).await?;
    if calls.is_empty() {
        return Ok(None);
    }
    let summary = trace_summary_from_calls(&calls);
    let views = calls
        .iter()
        .map(|call| llm_call_to_view(call, false))
        .collect();
    Ok(Some(LlmTraceView {
        summary,
        calls: views,
    }))
}

fn record_id_key(id: &RecordId) -> String {
    let key = match &id.key {
        surrealdb::types::RecordIdKey::String(value) => value.clone(),
        surrealdb::types::RecordIdKey::Uuid(value) => value.to_string(),
        surrealdb::types::RecordIdKey::Number(value) => value.to_string(),
        _ => return format!("{}:{:?}", id.table, id.key),
    };
    format!("{}:{}", id.table, key)
}

#[tracing::instrument(skip(db, filter))]
pub async fn list_llm_traces_by_case(
    db: &DB,
    case_id: &RecordId,
    filter: &LlmTraceFilter,
) -> anyhow::Result<Vec<LlmTraceSummary>> {
    let limit = filter.limit.unwrap_or(50);
    let call_filter = LlmCallFilter {
        case_id: Some(record_id_key(case_id)),
        kind: filter.kind.clone(),
        job_id: filter.job_id.clone(),
        artifact_id: filter.artifact_id.clone(),
        evidence_id: filter.evidence_id.clone(),
        has_error: filter.has_error,
        limit: Some(5000),
        ..Default::default()
    };
    let calls = list_llm_calls(db, &call_filter).await?;

    let mut traces: Vec<LlmTraceSummary> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for call in calls {
        if !seen.insert(call.trace_id.clone()) {
            continue;
        }
        let trace_calls = list_calls_by_trace(db, &call.trace_id).await?;
        if trace_calls.is_empty() {
            continue;
        }
        traces.push(trace_summary_from_calls(&trace_calls));
        if traces.len() >= limit as usize {
            break;
        }
    }

    traces.sort_by(|a, b| b.started_at.cmp(&a.started_at));
    Ok(traces)
}

fn trace_summary_from_calls(calls: &[LlmCall]) -> LlmTraceSummary {
    let first = &calls[0];
    let last = calls.last().unwrap_or(first);
    let had_error = calls.iter().any(|call| call.error.is_some());
    LlmTraceSummary {
        trace_id: first.trace_id.clone(),
        case_id: record_id_key(&first.case_id),
        root_kind: first.kind.clone(),
        call_count: calls.len() as u32,
        model: first.model.clone(),
        provider: first.provider.clone(),
        job_id: first.job_id.as_ref().map(record_id_key),
        artifact_id: first.artifact_id.as_ref().map(record_id_key),
        chat_message_id: first.chat_message_id.as_ref().map(record_id_key),
        started_at: first.created_at,
        ended_at: last.created_at,
        had_error,
    }
}

pub fn build_create_input(
    draft: meada_core::LlmCallDraft,
    kind: LlmCallKind,
    case_id: RecordId,
    context: meada_core::LlmCallContext,
    trace: &mut meada_core::LlmTraceScope,
    links: LlmCallLinks,
    error: Option<String>,
) -> CreateLlmCallInput {
    let seq = trace.take_seq();
    let parent_call_id = links.parent_call_id;
    CreateLlmCallInput {
        case_id,
        kind,
        provider: draft.provider,
        model: draft.model,
        temperature: draft.temperature,
        prompt: draft.prompt,
        raw_response: draft.raw_response,
        parsed_output: draft.parsed_output,
        context,
        duration_ms: Some(draft.duration_ms),
        error,
        trace_id: trace.trace_id.clone(),
        seq,
        round: links.round,
        parent_call_id,
        root_call_id: trace.root_call_id.clone(),
        job_id: links.job_id,
        artifact_id: links.artifact_id,
        evidence_id: links.evidence_id,
        chat_message_id: links.chat_message_id,
        community_id: links.community_id,
    }
}

#[derive(Debug, Clone, Default)]
pub struct LlmCallLinks {
    pub round: Option<u32>,
    pub parent_call_id: Option<RecordId>,
    pub job_id: Option<RecordId>,
    pub artifact_id: Option<RecordId>,
    pub evidence_id: Option<RecordId>,
    pub chat_message_id: Option<RecordId>,
    pub community_id: Option<RecordId>,
}

#[tracing::instrument(skip(db, input))]
pub async fn persist_llm_call(
    db: &DB,
    input: CreateLlmCallInput,
    trace: &mut meada_core::LlmTraceScope,
) -> anyhow::Result<LlmCall> {
    let call = create_llm_call(db, input).await?;
    trace.set_root(call.id.clone());

    let span = tracing::Span::current();
    span.record("llm_trace_id", &call.trace_id);
    span.record("llm_call_id", &record_id_key(&call.id));
    span.record("llm_call.kind", &call.kind);
    span.record("llm_call.model", &call.model);
    span.record("llm_call.seq", &(call.seq as u32));

    Ok(call)
}
