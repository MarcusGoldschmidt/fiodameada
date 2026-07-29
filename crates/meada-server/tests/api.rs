use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use http_body_util::BodyExt;
use meada::DB;
use meada_core::{
    ArtifactGroup, ArtifactValue, ChunkSourceKind, ContentHash, CreateArtifactInput,
    CreateCaseInput, CreateChunkInput, CreateEvidenceInput, CreateMentionInput, CreatePersonInput,
    CreateRelationInput, CreateSourceInput, EnqueueJobInput, ExtractorKind,
    MetadataTagEntry, MetadataValue, Pagination, PaginationKind, RelationKind, ReviewStatus,
    SessionEventInput, SessionEventLevel, SourceConfig, StartLoaderRunInput, StorageRef, TextSpan,
    UpsertChunksInput, UpsertExtractorRunInput, UpsertLoaderPaginationInput,
};
use meada_db::{DbConfig, connect};
use meada_server::app;
use meada_storage::FilesystemStorage;
use meada_worker::record_id_to_string;
use serde_json::json;
use tower::ServiceExt;

async fn test_db() -> Arc<DB> {
    Arc::new(connect(&DbConfig::memory()).await.unwrap())
}

fn test_storage() -> Arc<dyn meada_storage::StorageService> {
    Arc::new(FilesystemStorage::new_temp().unwrap())
}

async fn seed_case(db: &DB) -> (String, String) {
    let case = meada_db::cases::create_case(
        db,
        CreateCaseInput {
            name: "api-test".to_string(),
            description: None,
            metadata: json!({}),
        },
    )
    .await
    .unwrap();

    let source = meada_db::sources::create_source(
        db,
        CreateSourceInput {
            case_id: case.id.clone(),
            name: "folder".to_string(),
            config: SourceConfig::folder("/tmp"),
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    let evidence = meada_db::evidences::create_evidence(
        db,
        CreateEvidenceInput {
            case_id: case.id.clone(),
            parent_evidence_id: None,
            source_id: source.id.clone(),
            source_key: "file.txt".to_string(),
            hash: ContentHash::from_bytes(b"hello"),
            storage: None,
            local_path: Some("/tmp/file.txt".to_string()),
            mime_type: Some("text/plain".to_string()),
            size: 10,
            properties: json!({}),
            collected_at: chrono::Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    let evidence_id = record_id_to_string(&evidence.id);

    meada_db::jobs::enqueue_job(
        db,
        EnqueueJobInput {
            case_id: case.id.clone(),
            topic: meada_core::KIND_DISPATCH_EVIDENCE.to_string(),
            kind: "dispatch_evidence".to_string(),
            payload: json!({ "evidence_id": evidence_id }),
            max_attempts: 3,
        },
    )
    .await
    .unwrap();

    (record_id_to_string(&case.id), evidence_id)
}

async fn seed_case_with_blob(
    db: &DB,
    storage: &dyn meada_storage::StorageService,
) -> (String, String) {
    let content = b"hello blob";
    let hash = ContentHash::from_bytes(content);
    let storage_key = format!("blobs/{}", hash.sha256);
    storage.store(&storage_key, content).await.unwrap();

    let case = meada_db::cases::create_case(
        db,
        CreateCaseInput {
            name: "blob-test".to_string(),
            description: None,
            metadata: json!({}),
        },
    )
    .await
    .unwrap();

    let source = meada_db::sources::create_source(
        db,
        CreateSourceInput {
            case_id: case.id.clone(),
            name: "folder".to_string(),
            config: SourceConfig::folder("/tmp"),
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    let evidence = meada_db::evidences::create_evidence(
        db,
        CreateEvidenceInput {
            case_id: case.id.clone(),
            parent_evidence_id: None,
            source_id: source.id.clone(),
            source_key: "nested/file.txt".to_string(),
            hash,
            storage: Some(StorageRef {
                key: storage_key,
                size: content.len() as u64,
                content_type: Some("text/plain".to_string()),
            }),
            local_path: None,
            mime_type: Some("text/plain".to_string()),
            size: content.len() as u64,
            properties: json!({}),
            collected_at: chrono::Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    (
        record_id_to_string(&case.id),
        record_id_to_string(&evidence.id),
    )
}

#[tokio::test]
async fn api_cases_and_status() {
    let db = test_db().await;
    let storage = test_storage();
    let (case_id, evidence_id) = seed_case(&db).await;
    let router = app(db, storage, true);

    let response = router
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .uri("/api/v1/cases")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let cases: Vec<serde_json::Value> = serde_json::from_slice(&body).unwrap();
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0]["name"], "api-test");

    let response = router
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .uri(format!("/api/v1/cases/{case_id}/status"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let status: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status["evidence_count"], 1);
    assert!(status["jobs"]["queued"].as_i64().unwrap() >= 1);

    let response = router
        .oneshot(
            axum::http::Request::builder()
                .uri(format!("/api/v1/evidences/{evidence_id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
}

async fn seed_evidence_with_graph_data(db: &DB) -> (String, String) {
    let case = meada_db::cases::create_case(
        db,
        CreateCaseInput {
            name: "graph-detail".to_string(),
            description: None,
            metadata: json!({}),
        },
    )
    .await
    .unwrap();

    let source = meada_db::sources::create_source(
        db,
        CreateSourceInput {
            case_id: case.id.clone(),
            name: "folder".to_string(),
            config: SourceConfig::folder("/tmp"),
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    let root_evidence = meada_db::evidences::create_evidence(
        db,
        CreateEvidenceInput {
            case_id: case.id.clone(),
            parent_evidence_id: None,
            source_id: source.id.clone(),
            source_key: "report.txt".to_string(),
            hash: ContentHash::from_bytes(b"report body"),
            storage: None,
            local_path: Some("/tmp/report.txt".to_string()),
            mime_type: Some("text/plain".to_string()),
            size: 12,
            properties: json!({}),
            collected_at: chrono::Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    let evidence = meada_db::evidences::create_evidence(
        db,
        CreateEvidenceInput {
            case_id: case.id.clone(),
            parent_evidence_id: Some(root_evidence.id.clone()),
            source_id: source.id,
            source_key: "report.txt/extracted.txt".to_string(),
            hash: ContentHash::from_bytes(b"extracted body"),
            storage: None,
            local_path: Some("/tmp/report-extracted.txt".to_string()),
            mime_type: Some("text/plain".to_string()),
            size: 12,
            properties: json!({}),
            collected_at: chrono::Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    meada_db::chunks::upsert_chunks(
        db,
        UpsertChunksInput {
            case_id: case.id.clone(),
            evidence_id: evidence.id.clone(),
            artifact_id: None,
            chunks: vec![CreateChunkInput {
                case_id: case.id.clone(),
                evidence_id: evidence.id.clone(),
                artifact_id: None,
                chunk_index: 0,
                text: "Alice signed the contract.".to_string(),
                span_start: 0,
                span_end: 26,
                source_kind: ChunkSourceKind::EvidenceBody,
                content_hash: "abc123".to_string(),
                embedding: Some(vec![0.0; 768]),
                embedding_model: Some("mock-embed".to_string()),
            }],
        },
    )
    .await
    .unwrap();

    let person = meada_db::entities::create_person(
        db,
        CreatePersonInput {
            case_id: case.id.clone(),
            name: "Alice".to_string(),
            aliases: vec![],
            identifiers: json!({}),
            metadata: json!({}),
        },
    )
    .await
    .unwrap();

    let mention = meada_db::entities::create_mention(
        db,
        CreateMentionInput {
            case_id: case.id.clone(),
            entity_id: person.id.clone(),
            evidence_id: Some(evidence.id.clone()),
            artifact_id: None,
            span: Some(TextSpan {
                start: 0,
                end: 5,
                text: "Alice".to_string(),
            }),
            confidence: Some(0.95),
            extractor: "mock".to_string(),
        },
    )
    .await
    .unwrap();

    meada_db::entities::create_relation(
        db,
        CreateRelationInput {
            case_id: case.id,
            kind: RelationKind::Mentions,
            from_id: person.id,
            to_id: evidence.id.clone(),
            evidence_ids: vec![evidence.id.clone()],
            mention_ids: vec![mention.id],
            confidence: 0.9,
            review_status: ReviewStatus::Pending,
            justification: Some("Alice appears in report.".to_string()),
            metadata: json!({}),
        },
    )
    .await
    .unwrap();

    (
        record_id_to_string(&evidence.id),
        record_id_to_string(&root_evidence.id),
    )
}

#[tokio::test]
async fn api_evidence_detail_includes_chunks_mentions_relations() {
    let db = test_db().await;
    let storage = test_storage();
    let (evidence_id, root_evidence_id) = seed_evidence_with_graph_data(&db).await;
    let router = app(db, storage, true);

    let response = router
        .oneshot(
            axum::http::Request::builder()
                .uri(format!("/api/v1/evidences/{evidence_id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let detail: serde_json::Value = serde_json::from_slice(&body).unwrap();

    assert_eq!(detail["chunks"].as_array().unwrap().len(), 1);
    assert_eq!(detail["chunks"][0]["chunk_index"], 0);
    assert_eq!(detail["chunks"][0]["text"], "Alice signed the contract.");
    assert_eq!(detail["chunks"][0]["has_embedding"], true);

    assert_eq!(detail["mentions"].as_array().unwrap().len(), 1);
    assert_eq!(detail["mentions"][0]["entity_display_name"], "Alice");
    assert_eq!(detail["mentions"][0]["span_text"], "Alice");
    assert_eq!(
        detail["mentions"][0]["root_evidence_id"].as_str(),
        Some(root_evidence_id.as_str())
    );

    assert_eq!(detail["relations"].as_array().unwrap().len(), 1);
    assert_eq!(detail["relations"][0]["kind"], "Mentions");
    assert_eq!(
        detail["relations"][0]["justification"],
        "Alice appears in report."
    );
}

#[tokio::test]
async fn api_evidence_content_streams_blob() {
    let db = test_db().await;
    let storage = test_storage();
    let (_, evidence_id) = seed_case_with_blob(&db, storage.as_ref()).await;
    let router = app(db, storage.clone(), true);

    let response = router
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .uri(format!("/api/v1/evidences/{evidence_id}/content"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    assert_eq!(
        response
            .headers()
            .get("content-type")
            .and_then(|value| value.to_str().ok()),
        Some("text/plain")
    );
    let disposition = response
        .headers()
        .get("content-disposition")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    assert!(disposition.contains("inline"));
    assert!(disposition.contains("file.txt"));

    let body = response.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&body[..], b"hello blob");

    let response = router
        .oneshot(
            axum::http::Request::builder()
                .uri(format!(
                    "/api/v1/evidences/{evidence_id}/content?download=1"
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let disposition = response
        .headers()
        .get("content-disposition")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    assert!(disposition.contains("attachment"));
}

#[tokio::test]
async fn api_evidences_roots_only() {
    let db = test_db().await;
    let storage = test_storage();

    let case = meada_db::cases::create_case(
        &db,
        CreateCaseInput {
            name: "tree-test".to_string(),
            description: None,
            metadata: json!({}),
        },
    )
    .await
    .unwrap();

    let source = meada_db::sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case.id.clone(),
            name: "folder".to_string(),
            config: SourceConfig::folder("/tmp"),
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    let parent = meada_db::evidences::create_evidence(
        &db,
        CreateEvidenceInput {
            case_id: case.id.clone(),
            parent_evidence_id: None,
            source_id: source.id.clone(),
            source_key: "parent.txt".to_string(),
            hash: ContentHash::from_bytes(b"parent"),
            storage: None,
            local_path: None,
            mime_type: None,
            size: 6,
            properties: json!({}),
            collected_at: chrono::Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    meada_db::evidences::create_evidence(
        &db,
        CreateEvidenceInput {
            case_id: case.id.clone(),
            parent_evidence_id: Some(parent.id.clone()),
            source_id: source.id.clone(),
            source_key: "child.txt".to_string(),
            hash: ContentHash::from_bytes(b"child"),
            storage: None,
            local_path: None,
            mime_type: None,
            size: 5,
            properties: json!({}),
            collected_at: chrono::Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    let source_id = record_id_to_string(&source.id);
    let router = app(db, storage, true);

    let response = router
        .oneshot(
            axum::http::Request::builder()
                .uri(format!(
                    "/api/v1/evidences?source_id={source_id}&roots_only=true"
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let evidences: Vec<serde_json::Value> = serde_json::from_slice(&body).unwrap();
    assert_eq!(evidences.len(), 1);
    assert_eq!(evidences[0]["source_key"], "parent.txt");
}

#[tokio::test]
async fn api_evidences_by_root() {
    let db = test_db().await;
    let storage = test_storage();

    let case = meada_db::cases::create_case(
        &db,
        CreateCaseInput {
            name: "root-filter-test".to_string(),
            description: None,
            metadata: json!({}),
        },
    )
    .await
    .unwrap();

    let source = meada_db::sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case.id.clone(),
            name: "folder".to_string(),
            config: SourceConfig::folder("/tmp"),
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    let root = meada_db::evidences::create_evidence(
        &db,
        CreateEvidenceInput {
            case_id: case.id.clone(),
            parent_evidence_id: None,
            source_id: source.id.clone(),
            source_key: "archive.zip".to_string(),
            hash: ContentHash::from_bytes(b"archive"),
            storage: None,
            local_path: None,
            mime_type: None,
            size: 7,
            properties: json!({}),
            collected_at: chrono::Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    meada_db::evidences::create_evidence(
        &db,
        CreateEvidenceInput {
            case_id: case.id.clone(),
            parent_evidence_id: Some(root.id.clone()),
            source_id: source.id.clone(),
            source_key: "archive.zip::inner.txt".to_string(),
            hash: ContentHash::from_bytes(b"inner"),
            storage: None,
            local_path: None,
            mime_type: None,
            size: 5,
            properties: json!({}),
            collected_at: chrono::Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    let root_id = record_id_to_string(&root.id);
    let router = app(db, storage, true);

    let response = router
        .oneshot(
            axum::http::Request::builder()
                .uri(format!("/api/v1/evidences?root_evidence_id={root_id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let evidences: Vec<serde_json::Value> = serde_json::from_slice(&body).unwrap();
    assert_eq!(evidences.len(), 2);
    assert!(evidences.iter().any(|e| e["source_key"] == "archive.zip"));
    assert!(evidences.iter().any(|e| e["source_key"] == "archive.zip::inner.txt"));
    assert!(evidences
        .iter()
        .all(|e| e["root_evidence_id"].is_null() || e["root_evidence_id"] == root_id));
}

#[tokio::test]
async fn api_evidences_roots_paginated() {
    let db = test_db().await;
    let storage = test_storage();

    let case = meada_db::cases::create_case(
        &db,
        CreateCaseInput {
            name: "paged-test".to_string(),
            description: None,
            metadata: json!({}),
        },
    )
    .await
    .unwrap();

    let source = meada_db::sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case.id.clone(),
            name: "folder".to_string(),
            config: SourceConfig::folder("/tmp"),
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    for key in ["a-root.txt", "b-root.txt", "c-root.txt"] {
        meada_db::evidences::create_evidence(
            &db,
            CreateEvidenceInput {
                case_id: case.id.clone(),
                parent_evidence_id: None,
                source_id: source.id.clone(),
                source_key: key.to_string(),
                hash: ContentHash::from_bytes(key.as_bytes()),
                storage: None,
                local_path: None,
                mime_type: None,
                size: 1,
                properties: json!({}),
                collected_at: chrono::Utc::now(),
                body_text: None,
            },
        )
        .await
        .unwrap();
    }

    let source_id = record_id_to_string(&source.id);

    let response = app(db.clone(), storage.clone(), true)
        .oneshot(
            axum::http::Request::builder()
                .uri(format!(
                    "/api/v1/evidences?source_id={source_id}&roots_only=true&limit=2&offset=0"
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let page: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(page["total"], 3);
    assert_eq!(page["items"].as_array().unwrap().len(), 2);
    assert_eq!(page["items"][0]["source_key"], "a-root.txt");
    assert_eq!(page["items"][1]["source_key"], "b-root.txt");

    let response = app(db, storage, true)
        .oneshot(
            axum::http::Request::builder()
                .uri(format!(
                    "/api/v1/evidences?source_id={source_id}&roots_only=true&limit=2&offset=2"
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let page: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(page["total"], 3);
    assert_eq!(page["items"].as_array().unwrap().len(), 1);
    assert_eq!(page["items"][0]["source_key"], "c-root.txt");
}

#[tokio::test]
async fn search_endpoint_returns_scored_evidences() {
    let db = test_db().await;
    let storage = test_storage();

    let case = meada_db::cases::create_case(
        &db,
        CreateCaseInput {
            name: "search-api-test".to_string(),
            description: None,
            metadata: json!({}),
        },
    )
    .await
    .unwrap();

    let source = meada_db::sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case.id.clone(),
            name: "folder".to_string(),
            config: SourceConfig::folder("/tmp"),
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    meada_db::evidences::create_evidence(
        &db,
        CreateEvidenceInput {
            case_id: case.id.clone(),
            parent_evidence_id: None,
            source_id: source.id,
            source_key: "reports/annual-summary.pdf".to_string(),
            hash: ContentHash::from_bytes(b"annual"),
            storage: None,
            local_path: None,
            mime_type: Some("application/pdf".to_string()),
            size: 100,
            properties: json!({ "topic": "finance" }),
            collected_at: chrono::Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    let case_id = record_id_to_string(&case.id);

    let response = app(db, storage, true)
        .oneshot(
            axum::http::Request::builder()
                .uri(format!(
                    "/api/v1/search?case_id={case_id}&q=annual&limit=10&offset=0"
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let page: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(page["total"].as_u64().unwrap_or(0) >= 1);
    assert!(page["items"][0]["score"].as_f64().unwrap_or(0.0) > 0.0);
    assert!(
        page["items"][0]["evidence"]["source_key"]
            .as_str()
            .unwrap()
            .contains("annual-summary")
    );
}

#[tokio::test]
async fn search_endpoint_returns_artifact_match_metadata() {
    let db = test_db().await;
    let storage = test_storage();

    let case = meada_db::cases::create_case(
        &db,
        CreateCaseInput {
            name: "search-artifact-api-test".to_string(),
            description: None,
            metadata: json!({}),
        },
    )
    .await
    .unwrap();

    let source = meada_db::sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case.id.clone(),
            name: "folder".to_string(),
            config: SourceConfig::folder("/tmp"),
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    let evidence = meada_db::evidences::create_evidence(
        &db,
        CreateEvidenceInput {
            case_id: case.id.clone(),
            parent_evidence_id: None,
            source_id: source.id,
            source_key: "contracts/agreement.pdf".to_string(),
            hash: ContentHash::from_bytes(b"contract-body"),
            storage: None,
            local_path: None,
            mime_type: Some("application/pdf".to_string()),
            size: 1024,
            properties: json!({ "department": "legal" }),
            collected_at: chrono::Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    let mut tags = HashMap::new();
    tags.insert(
        "Author".to_string(),
        MetadataTagEntry {
            value: "Jane Doe".to_string(),
            group: "EXIF".to_string(),
        },
    );

    meada_db::artifacts::create_artifact(
        &db,
        CreateArtifactInput {
            case_id: case.id.clone(),
            evidence_id: evidence.id,
            artifact_group: ArtifactGroup::new("METADATA"),
            value: ArtifactValue::metadata(MetadataValue { tags }),
            properties: json!({ "extractor": "metadata" }),
        },
    )
    .await
    .unwrap();

    let case_id = record_id_to_string(&case.id);

    let response = app(db, storage, true)
        .oneshot(
            axum::http::Request::builder()
                .uri(format!(
                    "/api/v1/search?case_id={case_id}&q=Jane&limit=10&offset=0"
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let page: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(page["total"].as_u64().unwrap_or(0) >= 1);

    let artifact_match = page["items"][0]["matches"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| {
            m["field"]
                .as_str()
                .is_some_and(|field| field.contains("artifact"))
        })
        .expect("expected artifact match in response");

    assert_eq!(artifact_match["artifact_group"].as_str(), Some("METADATA"));
    assert_eq!(artifact_match["artifact_key"].as_str(), Some("metadata:full"));
    assert!(artifact_match["artifact_id"].as_str().is_some());
}

#[tokio::test]
async fn loader_pagination_detail_returns_session_events() {
    let db = test_db().await;
    let storage = test_storage();

    let case = meada_db::cases::create_case(
        &db,
        CreateCaseInput {
            name: "pagination-events".to_string(),
            description: None,
            metadata: json!({}),
        },
    )
    .await
    .unwrap();

    let source = meada_db::sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case.id.clone(),
            name: "folder".to_string(),
            config: SourceConfig::folder("/tmp"),
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    let run = meada_db::loader_runs::start_loader_run(
        &db,
        StartLoaderRunInput {
            case_id: case.id.clone(),
            source_id: source.id.clone(),
        },
    )
    .await
    .unwrap();

    let page = meada_db::loader_paginations::upsert_loader_pagination(
        &db,
        UpsertLoaderPaginationInput {
            case_id: case.id.clone(),
            source_id: source.id.clone(),
            loader_run_id: run.id.clone(),
            pagination: Pagination::new("root", PaginationKind::None),
        },
    )
    .await
    .unwrap();

    meada_db::session_events::record_session_events(
        &db,
        vec![SessionEventInput {
            case_id: case.id.clone(),
            loader_pagination_id: Some(page.id.clone()),
            extractor_run_id: None,
            level: SessionEventLevel::Info,
            message: "loaded page".to_string(),
            properties: json!({"items": 1}),
            created_at: chrono::Utc::now(),
        }],
    )
    .await
    .unwrap();

    let page_id = record_id_to_string(&page.id);
    let response = app(db, storage, true)
        .oneshot(
            axum::http::Request::builder()
                .uri(format!("/api/v1/loader-paginations/{page_id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let detail: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(detail["pagination_key"], "root");
    assert_eq!(detail["events"][0]["message"], "loaded page");
    assert_eq!(detail["events"][0]["properties"]["items"], 1);
}

#[tokio::test]
async fn extractor_run_detail_returns_session_events() {
    let db = test_db().await;
    let storage = test_storage();

    let case = meada_db::cases::create_case(
        &db,
        CreateCaseInput {
            name: "extractor-events".to_string(),
            description: None,
            metadata: json!({}),
        },
    )
    .await
    .unwrap();

    let source = meada_db::sources::create_source(
        &db,
        CreateSourceInput {
            case_id: case.id.clone(),
            name: "folder".to_string(),
            config: SourceConfig::folder("/tmp"),
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    let evidence = meada_db::evidences::create_evidence(
        &db,
        CreateEvidenceInput {
            case_id: case.id.clone(),
            parent_evidence_id: None,
            source_id: source.id.clone(),
            source_key: "doc.pdf".to_string(),
            hash: ContentHash::from_bytes(b"pdf"),
            storage: None,
            local_path: None,
            mime_type: Some("application/pdf".to_string()),
            size: 3,
            properties: json!({}),
            collected_at: chrono::Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    let run = meada_db::extractor_runs::upsert_extractor_run(
        &db,
        UpsertExtractorRunInput {
            case_id: case.id.clone(),
            evidence_id: evidence.id.clone(),
            extractor_kind: ExtractorKind::Metadata,
        },
    )
    .await
    .unwrap();

    meada_db::session_events::record_session_events(
        &db,
        vec![SessionEventInput {
            case_id: case.id.clone(),
            loader_pagination_id: None,
            extractor_run_id: Some(run.id.clone()),
            level: SessionEventLevel::Warn,
            message: "partial metadata".to_string(),
            properties: json!({"field": "Author"}),
            created_at: chrono::Utc::now(),
        }],
    )
    .await
    .unwrap();

    let run_id = record_id_to_string(&run.id);
    let response = app(db, storage, true)
        .oneshot(
            axum::http::Request::builder()
                .uri(format!("/api/v1/extractor-runs/{run_id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let detail: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(detail["extractor_kind"], "metadata");
    assert_eq!(detail["events"][0]["message"], "partial metadata");
    assert_eq!(detail["events"][0]["properties"]["field"], "Author");
}

#[tokio::test]
async fn reprocess_dead_job_endpoint_requeues_job() {
    let db = test_db().await;
    let storage = test_storage();

    let case = meada_db::cases::create_case(
        &db,
        CreateCaseInput {
            name: "reprocess-test".to_string(),
            description: None,
            metadata: json!({}),
        },
    )
    .await
    .unwrap();

    let job = meada_db::jobs::enqueue_job(
        &db,
        EnqueueJobInput {
            case_id: case.id.clone(),
            topic: "dispatch_evidence".to_string(),
            kind: "dispatch_evidence".to_string(),
            payload: json!({ "evidence_id": "evidence:1" }),
            max_attempts: 3,
        },
    )
    .await
    .unwrap();

    meada_db::jobs::claim_next_job(
        &db,
        "dispatch_evidence",
        "worker-1",
        Duration::from_secs(30),
    )
    .await
    .unwrap()
    .expect("claim");

    meada_db::jobs::dead_job(&db, &job.id, "fatal: test failure")
        .await
        .unwrap();

    let job_id = record_id_to_string(&job.id);
    let response = app(db.clone(), storage, true)
        .oneshot(
            axum::http::Request::builder()
                .method("POST")
                .uri(format!("/api/v1/jobs/{job_id}/reprocess"))
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let detail: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(detail["status"], "Queued");
    assert_eq!(detail["attempts"], 0);

    let events = detail["events"].as_array().unwrap();
    assert!(events.iter().any(|e| e["event"] == "Requeued"));
}
