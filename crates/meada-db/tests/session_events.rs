use chrono::Utc;
use meada_core::{
    ContentHash, CreateCaseInput, CreateEvidenceInput, CreateSourceInput, ExtractorKind,
    Pagination, PaginationKind, SessionEventInput, SessionEventLevel, SourceConfig,
    StartLoaderRunInput, UpsertExtractorRunInput, UpsertLoaderPaginationInput,
};
use meada_db::{
    DB, DbConfig, cases, connect, evidences, extractor_runs, loader_paginations, loader_runs,
    session_events, sources,
};
use surrealdb::types::RecordId;

async fn test_db() -> DB {
    connect(&DbConfig::memory()).await.unwrap()
}

async fn create_test_case(db: &DB) -> RecordId {
    cases::create_case(
        db,
        CreateCaseInput {
            name: "session-events".to_string(),
            description: None,
            metadata: serde_json::json!({}),
        },
    )
    .await
    .unwrap()
    .id
}

#[tokio::test]
async fn record_and_list_session_events_by_loader_pagination() {
    let db = test_db().await;
    let case_id = create_test_case(&db).await;

    let source = sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case_id.clone(),
            name: "folder".to_string(),
            config: SourceConfig::folder("/tmp"),
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    let run = loader_runs::start_loader_run(
        &db,
        StartLoaderRunInput {
            case_id: case_id.clone(),
            source_id: source.id.clone(),
        },
    )
    .await
    .unwrap();

    let page = loader_paginations::upsert_loader_pagination(
        &db,
        UpsertLoaderPaginationInput {
            case_id: case_id.clone(),
            source_id: source.id.clone(),
            loader_run_id: run.id.clone(),
            pagination: Pagination::new("root", PaginationKind::None),
        },
    )
    .await
    .unwrap();

    session_events::record_session_events(
        &db,
        vec![SessionEventInput {
            case_id: case_id.clone(),
            loader_pagination_id: Some(page.id.clone()),
            extractor_run_id: None,
            level: SessionEventLevel::Info,
            message: "found files".to_string(),
            properties: serde_json::json!({"count": 3}),
            created_at: Utc::now(),
        }],
    )
    .await
    .unwrap();

    let listed = session_events::list_session_events_by_loader_pagination(&db, &page.id)
        .await
        .unwrap();

    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].message, "found files");
    assert_eq!(listed[0].properties["count"], 3);
}

#[tokio::test]
async fn record_and_list_session_events_by_extractor_run() {
    let db = test_db().await;
    let case_id = create_test_case(&db).await;

    let source = sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case_id.clone(),
            name: "folder".to_string(),
            config: SourceConfig::folder("/tmp"),
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    let evidence = evidences::create_evidence(
        &db,
        CreateEvidenceInput {
            case_id: case_id.clone(),
            parent_evidence_id: None,
            source_id: source.id.clone(),
            source_key: "doc.pdf".to_string(),
            hash: ContentHash::from_bytes(b"pdf"),
            storage: None,
            local_path: None,
            mime_type: Some("application/pdf".to_string()),
            size: 3,
            properties: serde_json::json!({}),
            collected_at: Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    let run = extractor_runs::upsert_extractor_run(
        &db,
        UpsertExtractorRunInput {
            case_id: case_id.clone(),
            evidence_id: evidence.id.clone(),
            extractor_kind: ExtractorKind::Metadata,
        },
    )
    .await
    .unwrap();

    session_events::record_session_events(
        &db,
        vec![SessionEventInput {
            case_id: case_id.clone(),
            loader_pagination_id: None,
            extractor_run_id: Some(run.id.clone()),
            level: SessionEventLevel::Warn,
            message: "partial parse".to_string(),
            properties: serde_json::json!({"page": 2}),
            created_at: Utc::now(),
        }],
    )
    .await
    .unwrap();

    let listed = session_events::list_session_events_by_extractor_run(&db, &run.id)
        .await
        .unwrap();

    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].level, SessionEventLevel::Warn);
    assert_eq!(listed[0].properties["page"], 2);
}
