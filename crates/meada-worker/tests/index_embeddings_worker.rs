use std::time::Duration;

use meada::bus::SurrealBusConfig;
use meada::core::{
    ContentHash, CreateCaseInput, CreateEvidenceInput, CreateSourceInput, IndexEmbeddingsPayload,
    SourceConfig,
};
use meada::{BusConfig, DbConfig, MeadaConfig, StorageConfig, WorkerConfig};
use meada_core::IndexEmbeddingsPayloadValue;
use meada_db::chunks;
use meada_worker::{WorkerContext, handle_index_embeddings, record_id_to_string};

#[tokio::test]
async fn index_embeddings_creates_chunks_for_text_evidence() {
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
            name: "rag-index-test".to_string(),
            description: None,
            metadata: serde_json::json!({
                "rag": {
                    "enabled": true,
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

    let body = "First paragraph about contracts.\n\nSecond paragraph mentions lease agreement.";
    let hash = ContentHash::from_bytes(body.as_bytes());
    let storage_key = format!("blobs/{}", hash.sha256);
    meada
        .storage
        .store(&storage_key, body.as_bytes())
        .await
        .unwrap();

    let evidence = meada::db::evidences::create_evidence(
        &meada.db,
        CreateEvidenceInput {
            case_id: case.id.clone(),
            parent_evidence_id: None,
            source_id: source.id.clone(),
            source_key: "notes/contract.txt".to_string(),
            hash,
            storage: Some(meada::core::StorageRef {
                key: storage_key,
                size: body.len() as u64,
                content_type: Some("text/plain".to_string()),
            }),
            local_path: None,
            mime_type: Some("text/plain".to_string()),
            size: body.len() as u64,
            properties: serde_json::json!({}),
            collected_at: chrono::Utc::now(),
            body_text: Some(body.to_string()),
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

    handle_index_embeddings(
        &ctx,
        None,
        IndexEmbeddingsPayload {
            case_id: record_id_to_string(&case.id),
            value: IndexEmbeddingsPayloadValue::Evidence {
                case_id: record_id_to_string(&case.id),
                evidence_id: record_id_to_string(&evidence.id),
            },
        },
    )
    .await
    .unwrap();

    let stored = chunks::list_chunks_by_evidence(&meada.db, &evidence.id)
        .await
        .unwrap();
    assert!(!stored.is_empty(), "expected chunks in database");
    assert!(stored.iter().any(|chunk| chunk.text.contains("contract")));
    assert!(
        stored.iter().any(|chunk| chunk.embedding.is_some()),
        "expected mock embeddings"
    );
}
