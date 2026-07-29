use chrono::Utc;
use meada_core::{
    ArtifactGroup, ArtifactValue, CompleteLoaderPaginationInput, CreateArtifactInput,
    CreateCaseInput, CreateCompanyInput, CreateDocumentInput, CreateEvidenceInput,
    CreateMentionInput, CreatePersonInput, CreateRelationInput, CreateSourceInput, DocumentType,
    ExtractorKind, ExtractorRunStatus, FailLoaderPaginationInput, FailLoaderRunInput,
    LoaderPaginationMetrics, LoaderPaginationStatus, LoaderRunStatus, MetadataTagEntry,
    MetadataValue,
    Pagination, PaginationKind, ProcessingStatus, RecordExtractorRunErrorInput,
    RecordLoaderPaginationErrorInput, RelationKind, ReviewStatus, SkipExtractorRunInput,
    SkipLoaderPaginationInput, SourceConfig, StartLoaderPaginationInput, StartLoaderRunInput,
    TextSpan, UpsertExtractorRunInput, UpsertLoaderPaginationInput,
};
use meada_db::{
    artifacts, cases, entities, evidences, extractor_runs, loader_paginations, loader_runs,
    sources, DB, DbConfig, connect,
};
use surrealdb::types::RecordId;

async fn test_db() -> DB {
    connect(&DbConfig::memory()).await.unwrap()
}

async fn create_test_case(db: &DB, name: &str) -> RecordId {
    cases::create_case(
        db,
        CreateCaseInput {
            name: name.to_string(),
            description: None,
            metadata: serde_json::json!({}),
        },
    )
    .await
    .unwrap()
    .id
}

#[tokio::test]
async fn case_roundtrip() {
    let db = test_db().await;

    let case = cases::create_case(
        &db,
        CreateCaseInput {
            name: "Buscar Celular 19".to_string(),
            description: Some("Investigação de celular".to_string()),
            metadata: serde_json::json!({ "priority": "high" }),
        },
    )
    .await
    .unwrap();

    assert_eq!(case.name, "Buscar Celular 19");

    let fetched = cases::get_case(&db, &case.id).await.unwrap().unwrap();
    assert_eq!(fetched.id, case.id);
}

#[tokio::test]
async fn source_roundtrip() {
    let db = test_db().await;
    let case_id = create_test_case(&db, "source-case").await;

    let source = sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case_id.clone(),
            name: "docs".to_string(),
            config: SourceConfig::Folder {
                path: "/data".to_string(),
                copy_blobs: false,
            },
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    assert_eq!(source.name, "docs");
    assert_eq!(source.case_id, case_id);
    assert!(matches!(source.config, SourceConfig::Folder { .. }));

    let fetched = sources::get_source(&db, &source.id).await.unwrap().unwrap();
    assert_eq!(fetched.id, source.id);
}

#[tokio::test]
async fn loader_run_lifecycle() {
    let db = test_db().await;
    let case_id = create_test_case(&db, "run-case").await;

    let source = sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case_id.clone(),
            name: "run-test".to_string(),
            config: SourceConfig::Folder {
                path: "/tmp".to_string(),
                copy_blobs: false,
            },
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

    assert_eq!(run.status, LoaderRunStatus::Running);
    assert_eq!(run.case_id, case_id);
    assert!(run.finished_at.is_none());

    let completed = loader_runs::complete_loader_run(
        &db,
        meada_core::CompleteLoaderRunInput {
            loader_run_id: run.id.clone(),
        },
    )
    .await
    .unwrap();

    assert_eq!(completed.status, LoaderRunStatus::Completed);
    assert!(completed.finished_at.is_some());
}

#[tokio::test]
async fn get_latest_loader_run_returns_none_when_missing() {
    let db = test_db().await;
    let case_id = create_test_case(&db, "latest-run-case").await;

    let source = sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case_id.clone(),
            name: "latest-run-test".to_string(),
            config: SourceConfig::Folder {
                path: "/tmp".to_string(),
                copy_blobs: false,
            },
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    let latest = loader_runs::get_latest_loader_run(&db, &source.id)
        .await
        .unwrap();
    assert!(latest.is_none());
}

#[tokio::test]
async fn get_latest_loader_run_returns_most_recent() {
    let db = test_db().await;
    let case_id = create_test_case(&db, "latest-run-order-case").await;

    let source = sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case_id.clone(),
            name: "latest-run-order-test".to_string(),
            config: SourceConfig::Folder {
                path: "/tmp".to_string(),
                copy_blobs: false,
            },
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    let first = loader_runs::start_loader_run(
        &db,
        StartLoaderRunInput {
            case_id: case_id.clone(),
            source_id: source.id.clone(),
        },
    )
    .await
    .unwrap();

    loader_runs::complete_loader_run(
        &db,
        meada_core::CompleteLoaderRunInput {
            loader_run_id: first.id.clone(),
        },
    )
    .await
    .unwrap();

    let latest = loader_runs::get_latest_loader_run(&db, &source.id)
        .await
        .unwrap()
        .expect("expected latest loader run");

    assert_eq!(latest.id, first.id);
    assert_eq!(latest.status, LoaderRunStatus::Completed);
}

#[tokio::test]
async fn loader_pagination_lifecycle() {
    let db = test_db().await;
    let case_id = create_test_case(&db, "page-case").await;

    let source = sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case_id.clone(),
            name: "page-test".to_string(),
            config: SourceConfig::Folder {
                path: "/tmp".to_string(),
                copy_blobs: false,
            },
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
            pagination: Pagination::new("DIR", PaginationKind::Cursor {
                cursor: "".to_string(),
            }),
        },
    )
    .await
    .unwrap();

    assert_eq!(page.status, LoaderPaginationStatus::Pending);
    assert_eq!(page.case_id, case_id);

    let running = loader_paginations::start_loader_pagination(
        &db,
        StartLoaderPaginationInput {
            loader_pagination_id: page.id.clone(),
            job_id: None,
        },
    )
    .await
    .unwrap();

    assert_eq!(running.status, LoaderPaginationStatus::Running);
    assert_eq!(running.metrics_run_count, 1);

    let completed = loader_paginations::complete_loader_pagination(
        &db,
        CompleteLoaderPaginationInput {
            loader_pagination_id: page.id.clone(),
            items_count: 2,
            pages_count: 3,
            metrics: LoaderPaginationMetrics {
                bytes_collected: 100,
                run_count: 1,
                duration_ms: 50,
            },
        },
    )
    .await
    .unwrap();

    assert_eq!(completed.status, LoaderPaginationStatus::Completed);
    assert_eq!(completed.items_count, 2);
    assert_eq!(completed.pages_count, 3);
}

#[tokio::test]
async fn evidence_and_artifact_roundtrip() {
    let db = test_db().await;
    let case_id = create_test_case(&db, "evidence-case").await;

    let source = sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case_id.clone(),
            name: "evidence".to_string(),
            config: SourceConfig::Folder {
                path: "/tmp".to_string(),
                copy_blobs: false,
            },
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
            source_key: "file.txt".to_string(),
            hash: meada_core::ContentHash::from_bytes(b"hello"),
            storage: Some(meada_core::StorageRef {
                key: "blobs/abc".to_string(),
                size: 5,
                content_type: Some("text/plain".to_string()),
            }),
            local_path: None,
            mime_type: Some("text/plain".to_string()),
            size: 5,
            properties: serde_json::json!({ "kind": "file" }),
            collected_at: Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    assert_eq!(evidence.case_id, case_id);
    assert_eq!(evidence.hash_sha256, meada_core::ContentHash::from_bytes(b"hello").sha256);
    assert_eq!(evidence.status, ProcessingStatus::Stored);
    assert!(evidence.root_evidence_id.is_none());

    let artifact = artifacts::create_artifact(
        &db,
        CreateArtifactInput {
            case_id: case_id.clone(),
            evidence_id: evidence.id.clone(),
            artifact_group: ArtifactGroup::new("METADATA"),
            value: ArtifactValue::metadata({
                let mut tags = std::collections::HashMap::new();
                tags.insert(
                    "Title".to_string(),
                    MetadataTagEntry {
                        value: "hello".to_string(),
                        group: "PDF".to_string(),
                    },
                );
                MetadataValue { tags }
            }),
            properties: serde_json::json!({}),
        },
    )
    .await
    .unwrap();

    assert!(matches!(&*artifact.value, ArtifactValue::Metadata { .. }));
    assert_eq!(artifact.artifact_key, "metadata:full");
    assert_eq!(artifact.case_id, case_id);
    assert!(artifact.root_evidence_id.is_none());
    let listed = artifacts::list_artifacts_by_evidence(&db, &evidence.id)
        .await
        .unwrap();
    assert_eq!(listed.len(), 1);

    let by_case = artifacts::list_artifacts_by_case(&db, &case_id)
        .await
        .unwrap();
    assert_eq!(by_case.len(), 1);
    assert_eq!(by_case[0].id, artifact.id);
}

#[tokio::test]
async fn evidence_parent_roundtrip() {
    let db = test_db().await;
    let case_id = create_test_case(&db, "parent-evidence-case").await;

    let source = sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case_id.clone(),
            name: "parent-evidence".to_string(),
            config: SourceConfig::Folder {
                path: "/tmp".to_string(),
                copy_blobs: false,
            },
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    let parent = evidences::create_evidence(
        &db,
        CreateEvidenceInput {
            case_id: case_id.clone(),
            parent_evidence_id: None,
            source_id: source.id.clone(),
            source_key: "folder".to_string(),
            hash: meada_core::ContentHash::from_bytes(&[]),
            storage: None,
            local_path: None,
            mime_type: None,
            size: 0,
            properties: serde_json::json!({ "kind": "folder" }),
            collected_at: Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    let child = evidences::create_evidence(
        &db,
        CreateEvidenceInput {
            case_id: case_id.clone(),
            parent_evidence_id: Some(parent.id.clone()),
            source_id: source.id.clone(),
            source_key: "folder/file.txt".to_string(),
            hash: meada_core::ContentHash::from_bytes(b"hello"),
            storage: Some(meada_core::StorageRef {
                key: "blobs/abc".to_string(),
                size: 5,
                content_type: Some("text/plain".to_string()),
            }),
            local_path: None,
            mime_type: Some("text/plain".to_string()),
            size: 5,
            properties: serde_json::json!({ "kind": "file" }),
            collected_at: Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    assert_eq!(child.parent_evidence_id, Some(parent.id.clone()));
    assert!(parent.root_evidence_id.is_none());
    assert_eq!(child.root_evidence_id, Some(parent.id.clone()));

    let fetched = evidences::get_evidence(&db, &child.id)
        .await
        .unwrap()
        .expect("child evidence");
    assert_eq!(fetched.parent_evidence_id, Some(parent.id));
}

#[tokio::test]
async fn evidence_root_chain_roundtrip() {
    let db = test_db().await;
    let case_id = create_test_case(&db, "root-chain-case").await;

    let source = sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case_id.clone(),
            name: "root-chain".to_string(),
            config: SourceConfig::Folder {
                path: "/tmp".to_string(),
                copy_blobs: false,
            },
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    let root = evidences::create_evidence(
        &db,
        CreateEvidenceInput {
            case_id: case_id.clone(),
            parent_evidence_id: None,
            source_id: source.id.clone(),
            source_key: "archive.zip".to_string(),
            hash: meada_core::ContentHash::from_bytes(b"archive"),
            storage: None,
            local_path: None,
            mime_type: Some("application/zip".to_string()),
            size: 7,
            properties: serde_json::json!({}),
            collected_at: Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    let middle = evidences::create_evidence(
        &db,
        CreateEvidenceInput {
            case_id: case_id.clone(),
            parent_evidence_id: Some(root.id.clone()),
            source_id: source.id.clone(),
            source_key: "archive.zip::inner.pdf".to_string(),
            hash: meada_core::ContentHash::from_bytes(b"pdf"),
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

    let leaf = evidences::create_evidence(
        &db,
        CreateEvidenceInput {
            case_id: case_id.clone(),
            parent_evidence_id: Some(middle.id.clone()),
            source_id: source.id.clone(),
            source_key: "archive.zip::inner.pdf::text".to_string(),
            hash: meada_core::ContentHash::from_bytes(b"txt"),
            storage: None,
            local_path: None,
            mime_type: Some("text/plain".to_string()),
            size: 3,
            properties: serde_json::json!({}),
            collected_at: Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    assert!(root.root_evidence_id.is_none());
    assert_eq!(middle.root_evidence_id, Some(root.id.clone()));
    assert_eq!(leaf.root_evidence_id, Some(root.id.clone()));

    let tree = evidences::list_evidences_by_root(&db, &root.id).await.unwrap();
    assert_eq!(tree.len(), 3);
    assert!(tree.iter().any(|e| e.id == root.id));
    assert!(tree.iter().any(|e| e.id == middle.id));
    assert!(tree.iter().any(|e| e.id == leaf.id));

    let artifact = artifacts::create_artifact(
        &db,
        CreateArtifactInput {
            case_id: case_id.clone(),
            evidence_id: leaf.id.clone(),
            artifact_group: ArtifactGroup::new("TEXT"),
            value: ArtifactValue::metadata(MetadataValue::default()),
            properties: serde_json::json!({}),
        },
    )
    .await
    .unwrap();
    assert_eq!(artifact.root_evidence_id, Some(root.id.clone()));

    let artifacts = artifacts::list_artifacts_by_root_evidence(&db, &root.id)
        .await
        .unwrap();
    assert_eq!(artifacts.len(), 1);
    assert_eq!(artifacts[0].id, artifact.id);
}

#[tokio::test]
async fn entity_mention_relation_roundtrip() {
    let db = test_db().await;
    let case_id = create_test_case(&db, "graph-case").await;

    let person = entities::create_person(
        &db,
        CreatePersonInput {
            case_id: case_id.clone(),
            name: "Alice".to_string(),
            aliases: vec![],
            identifiers: serde_json::json!({}),
            metadata: serde_json::json!({}),
        },
    )
    .await
    .unwrap();

    let company = entities::create_company(
        &db,
        CreateCompanyInput {
            case_id: case_id.clone(),
            name: "Acme".to_string(),
            aliases: vec![],
            cnpj: None,
            metadata: serde_json::json!({}),
        },
    )
    .await
    .unwrap();

    let document = entities::create_document(
        &db,
        CreateDocumentInput {
            case_id: case_id.clone(),
            title: "Contract".to_string(),
            doc_type: DocumentType::Contract,
            date: None,
            parties: vec![person.id.clone(), company.id.clone()],
            signed_at: None,
            extra: serde_json::json!({ "clause_count": 5 }),
            metadata: serde_json::json!({}),
        },
    )
    .await
    .unwrap();

    assert!(matches!(document.doc_type, DocumentType::Contract));

    let source = sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case_id.clone(),
            name: "knowledge".to_string(),
            config: SourceConfig::Folder {
                path: "/tmp".to_string(),
                copy_blobs: false,
            },
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    let root_evidence = evidences::create_evidence(
        &db,
        CreateEvidenceInput {
            case_id: case_id.clone(),
            parent_evidence_id: None,
            source_id: source.id.clone(),
            source_key: "doc.pdf".to_string(),
            hash: meada_core::ContentHash::from_bytes(b"pdf"),
            storage: None,
            local_path: None,
            mime_type: None,
            size: 3,
            properties: serde_json::json!({}),
            collected_at: Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    let derived_evidence = evidences::create_evidence(
        &db,
        CreateEvidenceInput {
            case_id: case_id.clone(),
            parent_evidence_id: Some(root_evidence.id.clone()),
            source_id: source.id,
            source_key: "doc.pdf/page-1.txt".to_string(),
            hash: meada_core::ContentHash::from_bytes(b"page"),
            storage: None,
            local_path: None,
            mime_type: Some("text/plain".to_string()),
            size: 4,
            properties: serde_json::json!({}),
            collected_at: Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    let mention = entities::create_mention(
        &db,
        CreateMentionInput {
            case_id: case_id.clone(),
            entity_id: person.id.clone(),
            evidence_id: Some(derived_evidence.id.clone()),
            artifact_id: None,
            span: Some(TextSpan {
                start: 0,
                end: 5,
                text: "Alice".to_string(),
            }),
            confidence: Some(0.95),
            extractor: "ner".to_string(),
        },
    )
    .await
    .unwrap();

    assert_eq!(mention.span_text.as_deref(), Some("Alice"));
    assert_eq!(mention.root_evidence_id, Some(root_evidence.id.clone()));

    let relation = entities::create_relation(
        &db,
        CreateRelationInput {
            case_id: case_id.clone(),
            kind: RelationKind::PartyTo,
            from_id: person.id.clone(),
            to_id: document.id.clone(),
            evidence_ids: vec![derived_evidence.id.clone()],
            mention_ids: vec![mention.id.clone()],
            confidence: 0.9,
            review_status: ReviewStatus::Pending,
            justification: None,
            metadata: serde_json::json!({}),
        },
    )
    .await
    .unwrap();

    assert_eq!(relation.kind, RelationKind::PartyTo);
    assert_eq!(relation.review_status, ReviewStatus::Pending);

    let fetched_person: Option<meada_core::Person> =
        entities::get_entity(&db, &person.id).await.unwrap();
    assert!(fetched_person.is_some());
}

#[tokio::test]
async fn mention_without_span_persists_optional_fields() {
    let db = test_db().await;
    let case_id = create_test_case(&db, "mention-optional").await;

    let person = entities::create_person(
        &db,
        CreatePersonInput {
            case_id: case_id.clone(),
            name: "Bob".to_string(),
            aliases: Vec::new(),
            identifiers: serde_json::json!({}),
            metadata: serde_json::json!({}),
        },
    )
    .await
    .unwrap();

    let source = sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case_id.clone(),
            name: "folder".to_string(),
            config: SourceConfig::Folder {
                path: "/tmp".to_string(),
                copy_blobs: false,
            },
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
            source_id: source.id,
            source_key: "note.txt".to_string(),
            hash: meada_core::ContentHash::from_bytes(b"note"),
            storage: None,
            local_path: None,
            mime_type: Some("text/plain".to_string()),
            size: 4,
            properties: serde_json::json!({}),
            collected_at: Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    let mention = entities::create_mention(
        &db,
        CreateMentionInput {
            case_id: case_id.clone(),
            entity_id: person.id.clone(),
            evidence_id: Some(evidence.id.clone()),
            artifact_id: None,
            span: None,
            confidence: Some(0.82),
            extractor: "llm".to_string(),
        },
    )
    .await
    .unwrap();

    assert!(mention.span().is_none());
    assert_eq!(mention.confidence, Some(0.82));

    let exists = entities::mention_exists(
        &db,
        &case_id,
        &evidence.id,
        None,
        None,
        &person.id,
    )
    .await
    .unwrap();
    assert!(exists);
}

async fn create_loader_pagination_fixture(db: &DB) -> (RecordId, RecordId, meada_core::LoaderPagination) {
    let case_id = create_test_case(db, "error-case").await;

    let source = sources::create_source(
        db,
        CreateSourceInput {
            case_id: case_id.clone(),
            name: "error-test".to_string(),
            config: SourceConfig::Folder {
                path: "/tmp".to_string(),
                copy_blobs: false,
            },
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    let run = loader_runs::start_loader_run(
        db,
        StartLoaderRunInput {
            case_id: case_id.clone(),
            source_id: source.id.clone(),
        },
    )
    .await
    .unwrap();

    let page = loader_paginations::upsert_loader_pagination(
        db,
        UpsertLoaderPaginationInput {
            case_id: case_id.clone(),
            source_id: source.id.clone(),
            loader_run_id: run.id.clone(),
            pagination: Pagination::new("DIR", PaginationKind::Cursor {
                cursor: "".to_string(),
            }),
        },
    )
    .await
    .unwrap();

    let running = loader_paginations::start_loader_pagination(
        db,
        StartLoaderPaginationInput {
            loader_pagination_id: page.id.clone(),
            job_id: None,
        },
    )
    .await
    .unwrap();

    (case_id, run.id, running)
}

#[tokio::test]
async fn loader_pagination_records_retryable_error_without_finishing() {
    let db = test_db().await;
    let (_, _, page) = create_loader_pagination_fixture(&db).await;

    let updated = loader_paginations::record_loader_pagination_error(
        &db,
        RecordLoaderPaginationErrorInput {
            loader_pagination_id: page.id.clone(),
            error: "retryable: temp io error: disk full".to_string(),
        },
    )
    .await
    .unwrap();

    assert_eq!(updated.status, LoaderPaginationStatus::Running);
    assert_eq!(
        updated.error.as_deref(),
        Some("retryable: temp io error: disk full")
    );
    assert!(updated.error_at.is_some());
    assert!(updated.finished_at.is_none());
}

#[tokio::test]
async fn loader_pagination_skip_stores_reason() {
    let db = test_db().await;
    let (_, _, page) = create_loader_pagination_fixture(&db).await;

    let skipped = loader_paginations::skip_loader_pagination(
        &db,
        SkipLoaderPaginationInput {
            loader_pagination_id: page.id.clone(),
            error: "skipped: empty page".to_string(),
        },
    )
    .await
    .unwrap();

    assert_eq!(skipped.status, LoaderPaginationStatus::Skipped);
    assert_eq!(skipped.error.as_deref(), Some("skipped: empty page"));
    assert!(skipped.error_at.is_some());
    assert!(skipped.finished_at.is_some());
}

#[tokio::test]
async fn count_failed_loader_paginations_and_fail_run() {
    let db = test_db().await;
    let (_, run_id, page) = create_loader_pagination_fixture(&db).await;

    loader_paginations::fail_loader_pagination(
        &db,
        FailLoaderPaginationInput {
            loader_pagination_id: page.id,
            error: "fatal: not found: file".to_string(),
        },
    )
    .await
    .unwrap();

    let failed = loader_paginations::count_failed_loader_paginations(&db, &run_id)
        .await
        .unwrap();
    assert_eq!(failed, 1);

    let failed_run = loader_runs::fail_loader_run(
        &db,
        FailLoaderRunInput {
            loader_run_id: run_id.clone(),
            error: "1 pagination(s) failed".to_string(),
        },
    )
    .await
    .unwrap();

    assert_eq!(failed_run.status, LoaderRunStatus::Failed);
    assert_eq!(
        failed_run.error.as_deref(),
        Some("1 pagination(s) failed")
    );
}

#[tokio::test]
async fn extractor_run_records_retryable_error_and_skip_reason() {
    let db = test_db().await;
    let case_id = create_test_case(&db, "extractor-error-case").await;

    let source = sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case_id.clone(),
            name: "extractor-error".to_string(),
            config: SourceConfig::Folder {
                path: "/tmp".to_string(),
                copy_blobs: false,
            },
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
            hash: meada_core::ContentHash::from_bytes(b"pdf"),
            storage: Some(meada_core::StorageRef {
                key: "blobs/pdf".to_string(),
                size: 3,
                content_type: Some("application/pdf".to_string()),
            }),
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

    let running = extractor_runs::start_extractor_run(
        &db,
        meada_core::StartExtractorRunInput {
            extractor_run_id: run.id.clone(),
            job_id: None,
        },
    )
    .await
    .unwrap();

    let updated = extractor_runs::record_extractor_run_error(
        &db,
        RecordExtractorRunErrorInput {
            extractor_run_id: running.id.clone(),
            error: "retryable: temp io error: read failed".to_string(),
        },
    )
    .await
    .unwrap();

    assert_eq!(updated.status, ExtractorRunStatus::Running);
    assert_eq!(
        updated.error.as_deref(),
        Some("retryable: temp io error: read failed")
    );
    assert!(updated.error_at.is_some());
    assert!(updated.finished_at.is_none());

    let skipped = extractor_runs::skip_extractor_run(
        &db,
        SkipExtractorRunInput {
            extractor_run_id: running.id,
            error: "skipped: not applicable: encrypted pdf".to_string(),
        },
    )
    .await
    .unwrap();

    assert_eq!(skipped.status, ExtractorRunStatus::Skipped);
    assert_eq!(
        skipped.error.as_deref(),
        Some("skipped: not applicable: encrypted pdf")
    );
    assert!(skipped.error_at.is_some());
    assert!(skipped.finished_at.is_some());
}

#[tokio::test]
async fn evidence_list_queries() {
    let db = test_db().await;
    let case_id = create_test_case(&db, "list-case").await;

    let source_a = sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case_id.clone(),
            name: "source-a".to_string(),
            config: SourceConfig::Folder {
                path: "/a".to_string(),
                copy_blobs: false,
            },
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    let source_b = sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case_id.clone(),
            name: "source-b".to_string(),
            config: SourceConfig::Folder {
                path: "/b".to_string(),
                copy_blobs: false,
            },
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    let parent = evidences::create_evidence(
        &db,
        CreateEvidenceInput {
            case_id: case_id.clone(),
            parent_evidence_id: None,
            source_id: source_a.id.clone(),
            source_key: "archive.zip".to_string(),
            hash: meada_core::ContentHash::from_bytes(b"zip"),
            storage: None,
            local_path: None,
            mime_type: Some("application/zip".to_string()),
            size: 100,
            properties: serde_json::json!({}),
            collected_at: Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    let child = evidences::create_evidence(
        &db,
        CreateEvidenceInput {
            case_id: case_id.clone(),
            parent_evidence_id: Some(parent.id.clone()),
            source_id: source_a.id.clone(),
            source_key: "archive.zip/inner.txt".to_string(),
            hash: meada_core::ContentHash::from_bytes(b"txt"),
            storage: None,
            local_path: None,
            mime_type: Some("text/plain".to_string()),
            size: 10,
            properties: serde_json::json!({}),
            collected_at: Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    evidences::create_evidence(
        &db,
        CreateEvidenceInput {
            case_id: case_id.clone(),
            parent_evidence_id: None,
            source_id: source_b.id.clone(),
            source_key: "other.pdf".to_string(),
            hash: meada_core::ContentHash::from_bytes(b"pdf"),
            storage: None,
            local_path: None,
            mime_type: Some("application/pdf".to_string()),
            size: 20,
            properties: serde_json::json!({}),
            collected_at: Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    let by_case = evidences::list_evidences_by_case(&db, &case_id).await.unwrap();
    assert_eq!(by_case.len(), 3);

    let by_source = evidences::list_evidences_by_source(&db, &source_a.id)
        .await
        .unwrap();
    assert_eq!(by_source.len(), 2);

    let by_parent = evidences::list_evidences_by_parent(&db, &parent.id)
        .await
        .unwrap();
    assert_eq!(by_parent.len(), 1);
    assert_eq!(by_parent[0].id, child.id);
}

#[tokio::test]
async fn evidence_root_pagination() {
    let db = test_db().await;
    let case_id = create_test_case(&db, "paged-case").await;

    let source = sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case_id.clone(),
            name: "paged-source".to_string(),
            config: SourceConfig::Folder {
                path: "/paged".to_string(),
                copy_blobs: false,
            },
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    let parent = evidences::create_evidence(
        &db,
        CreateEvidenceInput {
            case_id: case_id.clone(),
            parent_evidence_id: None,
            source_id: source.id.clone(),
            source_key: "c-root.txt".to_string(),
            hash: meada_core::ContentHash::from_bytes(b"c"),
            storage: None,
            local_path: None,
            mime_type: None,
            size: 1,
            properties: serde_json::json!({}),
            collected_at: Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    for key in ["a-root.txt", "b-root.txt"] {
        evidences::create_evidence(
            &db,
            CreateEvidenceInput {
                case_id: case_id.clone(),
                parent_evidence_id: None,
                source_id: source.id.clone(),
                source_key: key.to_string(),
                hash: meada_core::ContentHash::from_bytes(key.as_bytes()),
                storage: None,
                local_path: None,
                mime_type: None,
                size: 1,
                properties: serde_json::json!({}),
                collected_at: Utc::now(),
            body_text: None,
            },
        )
        .await
        .unwrap();
    }

    evidences::create_evidence(
        &db,
        CreateEvidenceInput {
            case_id: case_id.clone(),
            parent_evidence_id: Some(parent.id.clone()),
            source_id: source.id.clone(),
            source_key: "child.txt".to_string(),
            hash: meada_core::ContentHash::from_bytes(b"child"),
            storage: None,
            local_path: None,
            mime_type: None,
            size: 1,
            properties: serde_json::json!({}),
            collected_at: Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    let total = evidences::count_root_evidences_by_source(&db, &source.id)
        .await
        .unwrap();
    assert_eq!(total, 3);

    let page1 = evidences::list_root_evidences_by_source_paged(&db, &source.id, 2, 0)
        .await
        .unwrap();
    assert_eq!(page1.total, 3);
    assert_eq!(page1.items.len(), 2);
    assert_eq!(page1.items[0].source_key, "a-root.txt");
    assert_eq!(page1.items[1].source_key, "b-root.txt");

    let page2 = evidences::list_root_evidences_by_source_paged(&db, &source.id, 2, 2)
        .await
        .unwrap();
    assert_eq!(page2.total, 3);
    assert_eq!(page2.items.len(), 1);
    assert_eq!(page2.items[0].source_key, "c-root.txt");
}
