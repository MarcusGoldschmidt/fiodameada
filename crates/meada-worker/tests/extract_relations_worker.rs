use std::time::Duration;

use meada::bus::SurrealBusConfig;
use meada::core::{
    ChunkSourceKind, ContentHash, CreateArtifactInput, CreateCaseInput, CreateChunkInput,
    CreateCompanyInput, CreateEvidenceInput, CreateMentionInput, CreatePersonInput,
    CreateSourceInput, ExtractRelationsPayload, RelationKind, ReviewStatus, SourceConfig,
    UpsertChunksInput,
};
use meada::{BusConfig, DbConfig, MeadaConfig, StorageConfig};
use meada_db::{artifacts, chunks, entities, jobs};
use meada_worker::{WorkerConfig, WorkerContext, handle_extract_relations, record_id_to_string};

#[tokio::test]
async fn extract_relations_creates_works_at_with_seed_rag_context() {
    let meada = MeadaConfig {
        db: DbConfig::memory(),
        bus: BusConfig::surreal(SurrealBusConfig {
            poll_interval: Duration::from_millis(10),
            ..Default::default()
        }),
        storage: StorageConfig::Memory,
    }
    .build()
    .await
    .unwrap();

    let case = meada::db::cases::create_case(
        &meada.db,
        CreateCaseInput {
            name: "relations-test".to_string(),
            description: None,
            metadata: serde_json::json!({
                "rag": {
                    "enabled": true,
                    "graph": {
                        "enabled": true,
                        "extraction": {
                            "provider": "mock",
                            "investigator": { "enabled": false }
                        }
                    },
                    "embedding": { "provider": "mock", "dimensions": 768 }
                }
            }),
        },
    )
    .await
    .unwrap();

    let source = meada::db::sources::create_source(
        &meada.db,
        CreateSourceInput {
            case_id: case.id.clone(),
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

    let evidence = meada::db::evidences::create_evidence(
        &meada.db,
        CreateEvidenceInput {
            case_id: case.id.clone(),
            parent_evidence_id: None,
            source_id: source.id.clone(),
            source_key: "doc.txt".to_string(),
            hash: ContentHash::from_bytes(b"relations"),
            storage: None,
            local_path: None,
            mime_type: Some("text/plain".to_string()),
            size: 18,
            properties: serde_json::json!({}),
            collected_at: chrono::Utc::now(),
            body_text: Some("Alice works at Acme".to_string()),
        },
    )
    .await
    .unwrap();

    let artifact = artifacts::create_artifact(
        &meada.db,
        CreateArtifactInput {
            case_id: case.id.clone(),
            evidence_id: evidence.id.clone(),
            artifact_group: meada::core::ArtifactGroup::new("TEXT"),
            value: meada::core::ArtifactValue::Metadata {
                data: Default::default(),
            },
            properties: serde_json::json!({}),
        },
    )
    .await
    .unwrap();

    let person = entities::create_person(
        &meada.db,
        CreatePersonInput {
            case_id: case.id.clone(),
            name: "Alice".to_string(),
            aliases: vec![],
            identifiers: serde_json::json!({}),
            metadata: serde_json::json!({}),
        },
    )
    .await
    .unwrap();

    let company = entities::create_company(
        &meada.db,
        CreateCompanyInput {
            case_id: case.id.clone(),
            name: "Acme".to_string(),
            aliases: vec![],
            cnpj: None,
            metadata: serde_json::json!({}),
        },
    )
    .await
    .unwrap();

    entities::create_mention(
        &meada.db,
        CreateMentionInput {
            case_id: case.id.clone(),
            entity_id: person.id.clone(),
            evidence_id: Some(evidence.id.clone()),
            artifact_id: Some(artifact.id.clone()),
            span: Some(meada::core::TextSpan {
                start: 0,
                end: 5,
                text: "Alice".to_string(),
            }),
            confidence: Some(0.9),
            extractor: "test".to_string(),
        },
    )
    .await
    .unwrap();

    entities::create_mention(
        &meada.db,
        CreateMentionInput {
            case_id: case.id.clone(),
            entity_id: company.id.clone(),
            evidence_id: Some(evidence.id.clone()),
            artifact_id: Some(artifact.id.clone()),
            span: Some(meada::core::TextSpan {
                start: 14,
                end: 18,
                text: "Acme".to_string(),
            }),
            confidence: Some(0.9),
            extractor: "test".to_string(),
        },
    )
    .await
    .unwrap();

    chunks::upsert_chunks(
        &meada.db,
        UpsertChunksInput {
            case_id: case.id.clone(),
            evidence_id: evidence.id.clone(),
            artifact_id: Some(artifact.id.clone()),
            chunks: vec![CreateChunkInput {
                case_id: case.id.clone(),
                evidence_id: evidence.id.clone(),
                artifact_id: Some(artifact.id.clone()),
                chunk_index: 0,
                text: "Alice works at Acme".to_string(),
                span_start: 0,
                span_end: 18,
                source_kind: ChunkSourceKind::EvidenceBody,
                content_hash: "hash-rel".to_string(),
                embedding: Some(vec![0.1; 768]),
                embedding_model: Some("mock".to_string()),
            }],
        },
    )
    .await
    .unwrap();

    let ctx = WorkerContext::new(
        meada.db.clone(),
        meada.storage.clone(),
        WorkerConfig {
            default_max_attempts: 3,
            ..Default::default()
        },
    );

    handle_extract_relations(
        &ctx,
        None,
        ExtractRelationsPayload {
            case_id: record_id_to_string(&case.id),
            artifact_id: record_id_to_string(&artifact.id),
        },
    )
    .await
    .unwrap();

    let relations =
        entities::list_relations_by_case(&meada.db, &case.id, &Default::default())
            .await
            .unwrap();

    assert_eq!(relations.len(), 1);
    assert_eq!(relations[0].kind, RelationKind::WorksAt);
    let endpoints = [&relations[0].from_id, &relations[0].to_id];
    assert!(endpoints.contains(&&person.id));
    assert!(endpoints.contains(&&company.id));
    assert_eq!(relations[0].review_status, ReviewStatus::Pending);
}

#[tokio::test]
async fn extract_relations_mock_investigator_creates_relation_with_audit() {
    let meada = MeadaConfig {
        db: DbConfig::memory(),
        bus: BusConfig::surreal(SurrealBusConfig {
            poll_interval: Duration::from_millis(10),
            ..Default::default()
        }),
        storage: StorageConfig::Memory,
    }
    .build()
    .await
    .unwrap();

    let case = meada::db::cases::create_case(
        &meada.db,
        CreateCaseInput {
            name: "investigator-test".to_string(),
            description: None,
            metadata: serde_json::json!({
                "rag": {
                    "enabled": true,
                    "graph": {
                        "enabled": true,
                        "extraction": {
                            "provider": "mock",
                            "static_enabled": false,
                            "investigator": { "enabled": true, "max_rounds": 2 }
                        }
                    },
                    "embedding": { "provider": "mock", "dimensions": 768 }
                }
            }),
        },
    )
    .await
    .unwrap();

    let source = meada::db::sources::create_source(
        &meada.db,
        CreateSourceInput {
            case_id: case.id.clone(),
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

    let evidence = meada::db::evidences::create_evidence(
        &meada.db,
        CreateEvidenceInput {
            case_id: case.id.clone(),
            parent_evidence_id: None,
            source_id: source.id.clone(),
            source_key: "doc.txt".to_string(),
            hash: ContentHash::from_bytes(b"inv"),
            storage: None,
            local_path: None,
            mime_type: Some("text/plain".to_string()),
            size: 18,
            properties: serde_json::json!({}),
            collected_at: chrono::Utc::now(),
            body_text: Some("Alice works at Acme".to_string()),
        },
    )
    .await
    .unwrap();

    let artifact = artifacts::create_artifact(
        &meada.db,
        CreateArtifactInput {
            case_id: case.id.clone(),
            evidence_id: evidence.id.clone(),
            artifact_group: meada::core::ArtifactGroup::new("TEXT"),
            value: meada::core::ArtifactValue::Metadata {
                data: Default::default(),
            },
            properties: serde_json::json!({}),
        },
    )
    .await
    .unwrap();

    let person = entities::create_person(
        &meada.db,
        CreatePersonInput {
            case_id: case.id.clone(),
            name: "Alice".to_string(),
            aliases: vec![],
            identifiers: serde_json::json!({}),
            metadata: serde_json::json!({}),
        },
    )
    .await
    .unwrap();

    let company = entities::create_company(
        &meada.db,
        CreateCompanyInput {
            case_id: case.id.clone(),
            name: "Acme".to_string(),
            aliases: vec![],
            cnpj: None,
            metadata: serde_json::json!({}),
        },
    )
    .await
    .unwrap();

    entities::create_mention(
        &meada.db,
        CreateMentionInput {
            case_id: case.id.clone(),
            entity_id: person.id.clone(),
            evidence_id: Some(evidence.id.clone()),
            artifact_id: Some(artifact.id.clone()),
            span: Some(meada::core::TextSpan {
                start: 0,
                end: 5,
                text: "Alice".to_string(),
            }),
            confidence: Some(0.9),
            extractor: "test".to_string(),
        },
    )
    .await
    .unwrap();

    entities::create_mention(
        &meada.db,
        CreateMentionInput {
            case_id: case.id.clone(),
            entity_id: company.id.clone(),
            evidence_id: Some(evidence.id.clone()),
            artifact_id: Some(artifact.id.clone()),
            span: Some(meada::core::TextSpan {
                start: 14,
                end: 18,
                text: "Acme".to_string(),
            }),
            confidence: Some(0.9),
            extractor: "test".to_string(),
        },
    )
    .await
    .unwrap();

    chunks::upsert_chunks(
        &meada.db,
        UpsertChunksInput {
            case_id: case.id.clone(),
            evidence_id: evidence.id.clone(),
            artifact_id: Some(artifact.id.clone()),
            chunks: vec![CreateChunkInput {
                case_id: case.id.clone(),
                evidence_id: evidence.id.clone(),
                artifact_id: Some(artifact.id.clone()),
                chunk_index: 0,
                text: "Alice works at Acme".to_string(),
                span_start: 0,
                span_end: 18,
                source_kind: ChunkSourceKind::EvidenceBody,
                content_hash: "hash-inv".to_string(),
                embedding: Some(vec![0.1; 768]),
                embedding_model: Some("mock".to_string()),
            }],
        },
    )
    .await
    .unwrap();

    let ctx = WorkerContext::new(
        meada.db.clone(),
        meada.storage.clone(),
        WorkerConfig {
            default_max_attempts: 3,
            ..Default::default()
        },
    );

    handle_extract_relations(
        &ctx,
        None,
        ExtractRelationsPayload {
            case_id: record_id_to_string(&case.id),
            artifact_id: record_id_to_string(&artifact.id),
        },
    )
    .await
    .unwrap();

    let relations =
        entities::list_relations_by_case(&meada.db, &case.id, &Default::default())
            .await
            .unwrap();

    assert_eq!(relations.len(), 1);
    assert_eq!(relations[0].kind, RelationKind::WorksAt);
    assert!(
        relations[0]
            .metadata
            .get("investigation")
            .is_some(),
        "investigator audit trail expected in metadata"
    );
}
