use meada_core::{
    CreateCaseInput, CreateLlmCallInput, LlmCallContext, LlmCallFilter, LlmCallKind, LlmTraceFilter,
    LlmTraceScope,
};
use meada_db::{cases, llm_calls, DB, DbConfig, connect};
use serde_json::json;
use surrealdb::types::{RecordId, RecordIdKey};

fn record_id_to_string(id: &RecordId) -> String {
    let key = match &id.key {
        RecordIdKey::String(value) => value.clone(),
        RecordIdKey::Uuid(value) => value.to_string(),
        RecordIdKey::Number(value) => value.to_string(),
        _ => return format!("{}:{:?}", id.table, id.key),
    };
    format!("{}:{}", id.table, key)
}

async fn test_db() -> DB {
    connect(&DbConfig::memory()).await.unwrap()
}

#[tokio::test]
async fn llm_call_create_list_and_trace() {
    let db = test_db().await;
    let case = cases::create_case(
        &db,
        CreateCaseInput {
            name: "llm-audit-case".to_string(),
            description: None,
            metadata: json!({}),
        },
    )
    .await
    .unwrap();

    let mut trace = LlmTraceScope::new();
    let trace_id = trace.trace_id.clone();

    let first = llm_calls::create_llm_call(
        &db,
        CreateLlmCallInput {
            case_id: case.id.clone(),
            kind: LlmCallKind::InvestigateRound,
            provider: "mock".to_string(),
            model: "mock-model".to_string(),
            temperature: Some(0.1),
            prompt: "round 1 prompt".to_string(),
            raw_response: r#"{"step":"use_tool"}"#.to_string(),
            parsed_output: json!({"step": "use_tool"}),
            context: LlmCallContext::default(),
            duration_ms: Some(12),
            error: None,
            trace_id: trace_id.clone(),
            seq: trace.take_seq(),
            round: Some(1),
            parent_call_id: None,
            root_call_id: None,
            job_id: None,
            artifact_id: None,
            evidence_id: None,
            chat_message_id: None,
            community_id: None,
        },
    )
    .await
    .unwrap();
    trace.set_root(first.id.clone());

    let second = llm_calls::create_llm_call(
        &db,
        CreateLlmCallInput {
            case_id: case.id.clone(),
            kind: LlmCallKind::InvestigateRound,
            provider: "mock".to_string(),
            model: "mock-model".to_string(),
            temperature: Some(0.1),
            prompt: "round 2 prompt".to_string(),
            raw_response: r#"{"step":"finish","relations":[]}"#.to_string(),
            parsed_output: json!({"step": "finish", "relations": []}),
            context: LlmCallContext::default(),
            duration_ms: Some(20),
            error: None,
            trace_id: trace_id.clone(),
            seq: trace.take_seq(),
            round: Some(2),
            parent_call_id: Some(first.id.clone()),
            root_call_id: trace.root_call_id.clone(),
            job_id: None,
            artifact_id: None,
            evidence_id: None,
            chat_message_id: None,
            community_id: None,
        },
    )
    .await
    .unwrap();

    let fetched = llm_calls::get_llm_call(&db, &first.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(fetched.prompt, "round 1 prompt");
    assert_eq!(fetched.trace_id, trace_id);

    let listed = llm_calls::list_llm_calls(
        &db,
        &LlmCallFilter {
            case_id: Some(record_id_to_string(&case.id)),
            trace_id: Some(trace_id.clone()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(listed.len(), 2);

    let trace_view = llm_calls::get_llm_trace(&db, &trace_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(trace_view.summary.call_count, 2);
    assert_eq!(trace_view.calls.len(), 2);
    assert_eq!(trace_view.calls[0].seq, 0);
    assert_eq!(trace_view.calls[1].seq, 1);
    assert_eq!(
        trace_view.calls[1].parent_call_id.as_deref(),
        Some(record_id_to_string(&first.id).as_str())
    );

    let summaries = llm_calls::list_llm_traces_by_case(
        &db,
        &case.id,
        &LlmTraceFilter::default(),
    )
    .await
    .unwrap();
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].trace_id, trace_id);
    assert_eq!(summaries[0].call_count, 2);
    assert!(!summaries[0].had_error);

    let _ = second;
}

#[tokio::test]
async fn llm_call_with_error_sets_had_error_on_trace() {
    let db = test_db().await;
    let case = cases::create_case(
        &db,
        CreateCaseInput {
            name: "llm-error-case".to_string(),
            description: None,
            metadata: json!({}),
        },
    )
    .await
    .unwrap();

    let mut trace = LlmTraceScope::new();
    let trace_id = trace.trace_id.clone();
    let error_msg = "invalid entity JSON: missing field `text`";

    let call = llm_calls::create_llm_call(
        &db,
        CreateLlmCallInput {
            case_id: case.id.clone(),
            kind: LlmCallKind::ExtractEntities,
            provider: "ollama".to_string(),
            model: "test-model".to_string(),
            temperature: Some(0.1),
            prompt: "extract entities".to_string(),
            raw_response: r#"{"entities":[{"entity_type":"person"}]}"#.to_string(),
            parsed_output: json!({"entities": [{"entity_type": "person"}]}),
            context: LlmCallContext::default(),
            duration_ms: Some(42),
            error: Some(error_msg.to_string()),
            trace_id: trace_id.clone(),
            seq: trace.take_seq(),
            round: None,
            parent_call_id: None,
            root_call_id: None,
            job_id: None,
            artifact_id: None,
            evidence_id: None,
            chat_message_id: None,
            community_id: None,
        },
    )
    .await
    .unwrap();
    trace.set_root(call.id.clone());

    let fetched = llm_calls::get_llm_call(&db, &call.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(fetched.error.as_deref(), Some(error_msg));

    let trace_view = llm_calls::get_llm_trace(&db, &trace_id)
        .await
        .unwrap()
        .unwrap();
    assert!(trace_view.summary.had_error);
    assert_eq!(trace_view.calls[0].error.as_deref(), Some(error_msg));

    let errored = llm_calls::list_llm_calls(
        &db,
        &LlmCallFilter {
            case_id: Some(record_id_to_string(&case.id)),
            has_error: Some(true),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(errored.len(), 1);
}
