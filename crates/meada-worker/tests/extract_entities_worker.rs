use std::time::Duration;

use meada::bus::SurrealBusConfig;
use meada::core::{
    ChunkSourceKind, ContentHash, CreateArtifactInput, CreateCaseInput, CreateChunkInput,
    CreateEvidenceInput, CreateSourceInput, CreateValueInput, ExtractEntitiesPayload,
    RegexMatchEntry, SourceConfig, UpsertChunksInput,
};
use meada::{BusConfig, DbConfig, MeadaConfig, StorageConfig};
use meada_db::{artifacts, chunks, entities, jobs, llm_calls};
use meada_worker::{WorkerConfig, WorkerContext, handle_extract_entities, record_id_to_string};

#[tokio::test]
async fn extract_entities_creates_static_mentions_and_enqueues_relations() {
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
            name: "entities-test".to_string(),
            description: None,
            metadata: serde_json::json!({
                "rag": {
                    "enabled": true,
                    "graph": {
                        "enabled": true,
                        "extraction": {
                            "provider": "mock",
                            "static_enabled": true,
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
            source_key: "contacts.txt".to_string(),
            hash: ContentHash::from_bytes(b"entities"),
            storage: None,
            local_path: None,
            mime_type: Some("text/plain".to_string()),
            size: 40,
            properties: serde_json::json!({}),
            collected_at: chrono::Utc::now(),
            body_text: Some(
                "alice@example.com works at 12.345.678/0001-90".to_string(),
            ),
        },
    )
    .await
    .unwrap();

    let regex_artifact = artifacts::create_artifact(
        &meada.db,
        CreateArtifactInput {
            case_id: case.id.clone(),
            evidence_id: evidence.id.clone(),
            artifact_group: meada::core::ArtifactGroup::new("REGEX"),
            value: meada::core::ArtifactValue::RegexMatches {
                data: meada::core::RegexMatchesValue {
                    group: "EMAIL".to_string(),
                    matches: vec![RegexMatchEntry {
                        raw: "alice@example.com".to_string(),
                        normalized: None,
                        span_start: 0,
                        span_end: 17,
                    }],
                },
            },
            properties: serde_json::json!({}),
        },
    )
    .await
    .unwrap();

    let cnpj_artifact = artifacts::create_artifact(
        &meada.db,
        CreateArtifactInput {
            case_id: case.id.clone(),
            evidence_id: evidence.id.clone(),
            artifact_group: meada::core::ArtifactGroup::new("REGEX"),
            value: meada::core::ArtifactValue::RegexMatches {
                data: meada::core::RegexMatchesValue {
                    group: "CNPJ".to_string(),
                    matches: vec![RegexMatchEntry {
                        raw: "12.345.678/0001-90".to_string(),
                        normalized: Some("12345678000190".to_string()),
                        span_start: 30,
                        span_end: 48,
                    }],
                },
            },
            properties: serde_json::json!({}),
        },
    )
    .await
    .unwrap();

    chunks::upsert_chunks(
        &meada.db,
        UpsertChunksInput {
            case_id: case.id.clone(),
            evidence_id: evidence.id.clone(),
            artifact_id: Some(regex_artifact.id.clone()),
            chunks: vec![CreateChunkInput {
                case_id: case.id.clone(),
                evidence_id: evidence.id.clone(),
                artifact_id: Some(regex_artifact.id.clone()),
                chunk_index: 0,
                text: "alice@example.com works at 12.345.678/0001-90".to_string(),
                span_start: 0,
                span_end: 48,
                source_kind: ChunkSourceKind::EvidenceBody,
                content_hash: "hash-ent".to_string(),
                embedding: Some(vec![0.1; 768]),
                embedding_model: Some("mock".to_string()),
            }],
        },
    )
    .await
    .unwrap();

    let job = jobs::enqueue_job(
        &meada.db,
        meada::core::EnqueueJobInput {
            case_id: case.id.clone(),
            topic: "extract_entities".to_string(),
            kind: "extract_entities".to_string(),
            payload: serde_json::to_value(ExtractEntitiesPayload {
                case_id: record_id_to_string(&case.id),
                artifact_id: record_id_to_string(&regex_artifact.id),
            })
            .unwrap(),
            max_attempts: 3,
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

    handle_extract_entities(
        &ctx,
        Some(job.id.clone()),
        ExtractEntitiesPayload {
            case_id: record_id_to_string(&case.id),
            artifact_id: record_id_to_string(&regex_artifact.id),
        },
    )
    .await
    .unwrap();

    let calls = llm_calls::list_llm_calls(
        &meada.db,
        &meada::core::LlmCallFilter {
            case_id: Some(record_id_to_string(&case.id)),
            job_id: Some(record_id_to_string(&job.id)),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(
        calls.iter().all(|call| call.job_id.as_ref() == Some(&job.id)),
        "expected all llm calls to reference the claimed job id"
    );
    assert!(!calls.is_empty(), "expected at least one llm call for entity extraction");

    let mentions =
        entities::list_mentions_by_evidence(&meada.db, &evidence.id)
            .await
            .unwrap();
    assert!(mentions.len() >= 2, "expected static mentions from regex artifacts");
    assert!(
        mentions.iter().any(|m| m.extractor == "static"),
        "expected at least one static mention"
    );

    let enqueued = jobs::list_jobs_by_case(
        &meada.db,
        jobs::ListJobsFilter {
            case_id: &case.id,
            topic: Some("extract_relations"),
            status: None,
            limit: None,
        },
    )
    .await
    .unwrap();
    assert!(!enqueued.is_empty(), "extract_relations should be enqueued");

    let _ = cnpj_artifact;
}

#[tokio::test]
async fn extract_entities_resolves_money_value_without_error() {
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
            name: "money-value-test".to_string(),
            description: None,
            metadata: serde_json::json!({
                "rag": {
                    "enabled": true,
                    "graph": {
                        "enabled": true,
                        "extraction": {
                            "provider": "mock",
                            "static_enabled": true,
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
            source_key: "invoice.txt".to_string(),
            hash: ContentHash::from_bytes(b"money"),
            storage: None,
            local_path: None,
            mime_type: Some("text/plain".to_string()),
            size: 20,
            properties: serde_json::json!({}),
            collected_at: chrono::Utc::now(),
            body_text: Some("total R$ 500,00".to_string()),
        },
    )
    .await
    .unwrap();

    let money_artifact = artifacts::create_artifact(
        &meada.db,
        CreateArtifactInput {
            case_id: case.id.clone(),
            evidence_id: evidence.id.clone(),
            artifact_group: meada::core::ArtifactGroup::new("REGEX"),
            value: meada::core::ArtifactValue::RegexMatches {
                data: meada::core::RegexMatchesValue {
                    group: "MONEY".to_string(),
                    matches: vec![RegexMatchEntry {
                        raw: "R$ 500,00".to_string(),
                        normalized: None,
                        span_start: 6,
                        span_end: 16,
                    }],
                },
            },
            properties: serde_json::json!({}),
        },
    )
    .await
    .unwrap();

    chunks::upsert_chunks(
        &meada.db,
        UpsertChunksInput {
            case_id: case.id.clone(),
            evidence_id: evidence.id.clone(),
            artifact_id: Some(money_artifact.id.clone()),
            chunks: vec![CreateChunkInput {
                case_id: case.id.clone(),
                evidence_id: evidence.id.clone(),
                artifact_id: Some(money_artifact.id.clone()),
                chunk_index: 0,
                text: "total R$ 500,00".to_string(),
                span_start: 0,
                span_end: 16,
                source_kind: ChunkSourceKind::EvidenceBody,
                content_hash: "hash-money".to_string(),
                embedding: Some(vec![0.1; 768]),
                embedding_model: Some("mock".to_string()),
            }],
        },
    )
    .await
    .unwrap();

    let existing_value = entities::create_value(
        &meada.db,
        CreateValueInput {
            case_id: case.id.clone(),
            amount: 0.0,
            currency: "BRL".to_string(),
            date: None,
            metadata: serde_json::json!({ "raw": "R$ 500,00" }),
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

    let payload = ExtractEntitiesPayload {
        case_id: record_id_to_string(&case.id),
        artifact_id: record_id_to_string(&money_artifact.id),
    };

    handle_extract_entities(&ctx, None, payload)
        .await
        .unwrap();

    let mentions =
        entities::list_mentions_by_evidence(&meada.db, &evidence.id)
            .await
            .unwrap();
    assert!(
        mentions
            .iter()
            .any(|m| m.extractor == "static" && m.entity_id == existing_value.id),
        "expected static mention linked to pre-existing value entity"
    );
}
