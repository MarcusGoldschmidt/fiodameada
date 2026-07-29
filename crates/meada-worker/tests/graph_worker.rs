use std::time::Duration;

use meada::bus::SurrealBusConfig;
use meada::core::{
    ChunkSourceKind, ContentHash, CreateCaseInput, CreateChunkInput, CreateCompanyInput,
    CreateEvidenceInput, CreateMentionInput, CreatePersonInput, CreateRelationInput,
    CreateSourceInput, RelationKind, ReviewStatus, SourceConfig, UpdateGraphPayload,
    UpsertChunksInput,
};
use meada::{BusConfig, DbConfig, MeadaConfig, StorageConfig};
use meada_db::{chunks, entities, graph_communities};
use meada_worker::{WorkerConfig, WorkerContext, handle_update_graph, record_id_to_string};

#[tokio::test]
async fn update_graph_builds_communities_with_summaries() {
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
            name: "graph-test".to_string(),
            description: None,
            metadata: serde_json::json!({
                "rag": {
                    "enabled": true,
                    "graph": { "enabled": true, "communities": { "min_size": 2 } },
                    "generation": { "provider": "mock" },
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
            hash: ContentHash::from_bytes(b"graph"),
            storage: None,
            local_path: None,
            mime_type: Some("text/plain".to_string()),
            size: 5,
            properties: serde_json::json!({}),
            collected_at: chrono::Utc::now(),
            body_text: Some("Alice works at Acme".to_string()),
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

    let mention = entities::create_mention(
        &meada.db,
        CreateMentionInput {
            case_id: case.id.clone(),
            entity_id: person.id.clone(),
            evidence_id: Some(evidence.id.clone()),
            artifact_id: None,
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

    entities::create_relation(
        &meada.db,
        CreateRelationInput {
            case_id: case.id.clone(),
            kind: RelationKind::WorksAt,
            from_id: person.id.clone(),
            to_id: company.id.clone(),
            evidence_ids: vec![evidence.id.clone()],
            mention_ids: vec![mention.id.clone()],
            confidence: 0.8,
            review_status: ReviewStatus::Pending,
            justification: Some("test relation".to_string()),
            metadata: serde_json::json!({}),
        },
    )
    .await
    .unwrap();

    chunks::upsert_chunks(
        &meada.db,
        UpsertChunksInput {
            case_id: case.id.clone(),
            evidence_id: evidence.id.clone(),
            artifact_id: None,
            chunks: vec![CreateChunkInput {
                case_id: case.id.clone(),
                evidence_id: evidence.id.clone(),
                artifact_id: None,
                chunk_index: 0,
                text: "Alice works at Acme".to_string(),
                span_start: 0,
                span_end: 18,
                source_kind: ChunkSourceKind::EvidenceBody,
                content_hash: "hash-1".to_string(),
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

    handle_update_graph(
        &ctx,
        None,
        UpdateGraphPayload {
            case_id: record_id_to_string(&case.id),
            relation_ids: vec![],
        },
    )
    .await
    .unwrap();

    let communities = graph_communities::list_graph_communities_by_case(&meada.db, &case.id)
        .await
        .unwrap();
    assert!(!communities.is_empty(), "expected at least one community");
    assert!(
        !communities[0].summary.is_empty(),
        "expected community summary"
    );
}
