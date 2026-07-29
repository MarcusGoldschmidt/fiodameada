use meada_core::{
    ChatMessageRole, LlmCallContext, LlmCallDraft, LlmCallFilter, LlmCallKind, LlmCallView,
    LlmHistoryTurn, LlmTraceFilter, LlmTraceScope, LlmTraceSummary, LlmTraceView, llm_call_to_view,
};
use meada_db::llm_calls::{build_create_input, persist_llm_call, LlmCallLinks};
use meada_db::{llm_calls, DB};
use surrealdb::types::RecordId;

use meada_worker::{parse_record_id, record_id_to_string};

pub async fn persist_api_llm_call(
    db: &DB,
    case_id: &RecordId,
    kind: LlmCallKind,
    draft: LlmCallDraft,
    context: LlmCallContext,
    links: LlmCallLinks,
    error: Option<String>,
) -> anyhow::Result<(String, RecordId)> {
    let mut trace = LlmTraceScope::new();
    let input = build_create_input(
        draft,
        kind,
        case_id.clone(),
        context,
        &mut trace,
        links,
        error,
    );
    let call = persist_llm_call(db, input, &mut trace).await?;
    Ok((trace.trace_id, call.id))
}

pub fn history_to_llm_context(history: &[(ChatMessageRole, String)]) -> Vec<LlmHistoryTurn> {
    history
        .iter()
        .map(|(role, content)| LlmHistoryTurn {
            role: *role,
            content: content.clone(),
        })
        .collect()
}

pub async fn list_case_llm_calls(
    db: &DB,
    case_id: &RecordId,
    mut filter: LlmCallFilter,
) -> anyhow::Result<Vec<LlmCallView>> {
    let summary = filter.summary.unwrap_or(false);
    filter.case_id = Some(record_id_to_string(case_id));
    let calls = llm_calls::list_llm_calls(db, &filter).await?;
    Ok(calls
        .iter()
        .map(|call| llm_call_to_view(call, summary))
        .collect())
}

pub async fn get_llm_call(db: &DB, id: &str) -> anyhow::Result<Option<LlmCallView>> {
    let call_id = parse_record_id(id)?;
    let call = llm_calls::get_llm_call(db, &call_id).await?;
    Ok(call.as_ref().map(|row| llm_call_to_view(row, false)))
}

pub async fn list_case_llm_traces(
    db: &DB,
    case_id: &RecordId,
    filter: LlmTraceFilter,
) -> anyhow::Result<Vec<LlmTraceSummary>> {
    llm_calls::list_llm_traces_by_case(db, case_id, &filter).await
}

pub async fn get_llm_trace(db: &DB, trace_id: &str) -> anyhow::Result<Option<LlmTraceView>> {
    llm_calls::get_llm_trace(db, trace_id).await
}

pub async fn list_job_llm_traces(
    db: &DB,
    case_id: &RecordId,
    job_id: &RecordId,
) -> anyhow::Result<Vec<LlmTraceSummary>> {
    list_case_llm_traces(
        db,
        case_id,
        LlmTraceFilter {
            job_id: Some(record_id_to_string(job_id)),
            ..Default::default()
        },
    )
    .await
}

pub async fn list_artifact_llm_traces(
    db: &DB,
    case_id: &RecordId,
    artifact_id: &RecordId,
) -> anyhow::Result<Vec<LlmTraceSummary>> {
    list_case_llm_traces(
        db,
        case_id,
        LlmTraceFilter {
            artifact_id: Some(record_id_to_string(artifact_id)),
            ..Default::default()
        },
    )
    .await
}

pub async fn list_evidence_llm_traces(
    db: &DB,
    case_id: &RecordId,
    evidence_id: &RecordId,
) -> anyhow::Result<Vec<LlmTraceSummary>> {
    list_case_llm_traces(
        db,
        case_id,
        LlmTraceFilter {
            evidence_id: Some(record_id_to_string(evidence_id)),
            ..Default::default()
        },
    )
    .await
}
