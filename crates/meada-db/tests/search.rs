use chrono::Utc;
use meada_core::{
    ArtifactGroup, ArtifactValue, ContentHash, CreateArtifactInput, CreateCaseInput,
    CreateEvidenceInput, CreateSourceInput, MetadataTagEntry, MetadataValue, SourceConfig,
};
use meada_db::{DbConfig, artifacts, cases, connect, evidences, search, sources};
use meada_storage::{MemoryStorage, StorageService};
use std::collections::HashMap;
use std::sync::Arc;
use surrealdb::types::RecordId;

async fn test_db() -> meada_db::DB {
    connect(&DbConfig::memory()).await.unwrap()
}

async fn seed_search_fixture(db: &meada_db::DB) -> (RecordId, ContentHash) {
    let case = cases::create_case(
        db,
        CreateCaseInput {
            name: "search-test".to_string(),
            description: None,
            metadata: serde_json::json!({}),
        },
    )
    .await
    .unwrap();

    let source = sources::create_source(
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

    let hash = ContentHash::from_bytes(b"contract-body");
    let evidence = evidences::create_evidence(
        db,
        CreateEvidenceInput {
            case_id: case.id.clone(),
            parent_evidence_id: None,
            source_id: source.id,
            source_key: "contracts/agreement.pdf".to_string(),
            hash: hash.clone(),
            storage: None,
            local_path: None,
            mime_type: Some("application/pdf".to_string()),
            size: 1024,
            properties: serde_json::json!({ "department": "legal" }),
            collected_at: Utc::now(),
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

    artifacts::create_artifact(
        db,
        CreateArtifactInput {
            case_id: case.id.clone(),
            evidence_id: evidence.id,
            artifact_group: ArtifactGroup::new("METADATA"),
            value: ArtifactValue::metadata(MetadataValue { tags }),
            properties: serde_json::json!({ "extractor": "metadata" }),
        },
    )
    .await
    .unwrap();

    (case.id, hash)
}

#[tokio::test]
async fn search_finds_evidence_by_source_key() {
    let db = test_db().await;
    let (case_id, _) = seed_search_fixture(&db).await;

    let page = search::search_evidences(&db, &case_id, "agreement", 50, 0, None)
        .await
        .unwrap();

    assert!(!page.items.is_empty());
    assert!(page.items[0].evidence.source_key.contains("agreement.pdf"));
    assert!(page.items[0].score > 0.0);
}

#[tokio::test]
async fn search_finds_evidence_via_artifact_metadata() {
    let db = test_db().await;
    let (case_id, _) = seed_search_fixture(&db).await;

    let page = search::search_evidences(&db, &case_id, "Jane", 50, 0, None)
        .await
        .unwrap();

    assert!(!page.items.is_empty());
    let artifact_match = page.items[0]
        .matches
        .iter()
        .find(|m| m.field.contains("artifact"))
        .expect("expected artifact match");
    assert_eq!(artifact_match.artifact_group.as_deref(), Some("METADATA"));
    assert_eq!(artifact_match.artifact_key.as_deref(), Some("metadata:full"));
    assert!(artifact_match.artifact_id.is_some());
}

#[tokio::test]
async fn search_finds_evidence_by_exact_hash() {
    let db = test_db().await;
    let (case_id, hash) = seed_search_fixture(&db).await;

    let page = search::search_evidences(&db, &case_id, &hash.sha256, 50, 0, None)
        .await
        .unwrap();

    assert_eq!(page.items.len(), 1);
    assert_eq!(page.items[0].score, 100.0);
    assert!(page.items[0].matches.iter().any(|m| m.field == "hash"));
}

#[tokio::test]
async fn search_finds_text_body_content() {
    let db = test_db().await;
    let case = cases::create_case(
        &db,
        CreateCaseInput {
            name: "text-body-search".to_string(),
            description: None,
            metadata: serde_json::json!({}),
        },
    )
    .await
    .unwrap();

    let source = sources::create_source(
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

    let storage = Arc::new(MemoryStorage::new());
    let content = b"unique searchable phrase in body";
    let hash = ContentHash::from_bytes(content);
    let storage_key = format!("blobs/{}", hash.sha256);
    storage.store(&storage_key, content).await.unwrap();

    evidences::create_evidence(
        &db,
        CreateEvidenceInput {
            case_id: case.id.clone(),
            parent_evidence_id: None,
            source_id: source.id,
            source_key: "notes/memo.txt".to_string(),
            hash,
            storage: Some(meada_core::StorageRef {
                key: storage_key,
                size: content.len() as u64,
                content_type: Some("text/plain".to_string()),
            }),
            local_path: None,
            mime_type: Some("text/plain".to_string()),
            size: content.len() as u64,
            properties: serde_json::json!({}),
            collected_at: Utc::now(),
            body_text: Some("unique searchable phrase in body".to_string()),
        },
    )
    .await
    .unwrap();

    let page = search::search_evidences(
        &db,
        &case.id,
        "searchable phrase",
        50,
        0,
        Some(storage.as_ref()),
    )
    .await
    .unwrap();

    assert!(!page.items.is_empty());
    assert!(
        page.items[0]
            .evidence
            .search_text
            .as_deref()
            .is_some_and(|text| text.contains("searchable phrase"))
    );
}

#[tokio::test]
async fn search_rejects_short_query() {
    let db = test_db().await;
    let (case_id, _) = seed_search_fixture(&db).await;

    match search::search_evidences(&db, &case_id, "a", 50, 0, None).await {
        Ok(_) => panic!("expected short query to fail"),
        Err(err) => assert!(err.to_string().contains("at least 2 characters")),
    }
}
