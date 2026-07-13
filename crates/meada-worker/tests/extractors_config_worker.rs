use std::time::Duration;

use meada::bus::SurrealBusConfig;
use meada::core::{
    ContentHash, CreateCaseInput, CreateEvidenceInput, CreateSourceInput, DispatchEvidencePayload,
    ExtractorKind, ExtractorRunStatus, SourceConfig,
};
use meada::{BusConfig, DbConfig, MeadaConfig, MessageBus, StorageConfig, WorkerConfig};
use meada_worker::{record_id_to_string, DispatchEvidenceMessage};
use tokio::time;

async fn setup_meada() -> meada::Meada {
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

    meada
        .register_workers(WorkerConfig {
            default_max_attempts: 3,
            ..Default::default()
        })
        .await
        .unwrap();

    meada
}

#[tokio::test]
async fn dispatch_skips_disabled_regex_extractor() {
    let meada = setup_meada().await;

    let case = meada::db::cases::create_case(
        &meada.db,
        CreateCaseInput {
            name: "regex-disabled-test".to_string(),
            description: None,
            metadata: serde_json::json!({
                "extractors": {
                    "regex": { "enabled": false }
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

    let content = b"contato joao@example.com";
    let hash = ContentHash::from_bytes(content);
    let storage_key = format!("blobs/{}", hash.sha256);
    meada
        .storage
        .store(&storage_key, content)
        .await
        .unwrap();

    let evidence = meada::db::evidences::create_evidence(
        &meada.db,
        CreateEvidenceInput {
            case_id: case.id.clone(),
            parent_evidence_id: None,
            source_id: source.id.clone(),
            source_key: "notes.txt".to_string(),
            hash,
            storage: Some(meada::core::StorageRef {
                key: storage_key,
                size: content.len() as u64,
                content_type: Some("text/plain".to_string()),
            }),
            local_path: None,
            mime_type: Some("text/plain".to_string()),
            size: content.len() as u64,
            properties: serde_json::json!({}),
            collected_at: chrono::Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    meada
        .bus
        .publish(DispatchEvidenceMessage(DispatchEvidencePayload {
            case_id: record_id_to_string(&case.id),
            evidence_id: record_id_to_string(&evidence.id),
            parent_evidence_id: None,
        }))
        .await
        .unwrap();

    time::sleep(Duration::from_secs(2)).await;

    let primary_run = meada::db::extractor_runs::get_extractor_run_by_key(
        &meada.db,
        &case.id,
        &evidence.id,
        ExtractorKind::Primary.as_str(),
    )
    .await
    .unwrap()
    .expect("primary extractor run");

    assert_eq!(primary_run.status, ExtractorRunStatus::Completed);

    let regex_run = meada::db::extractor_runs::get_extractor_run_by_key(
        &meada.db,
        &case.id,
        &evidence.id,
        ExtractorKind::Regex.as_str(),
    )
    .await
    .unwrap();

    assert!(regex_run.is_none());

    let artifacts =
        meada::db::artifacts::list_artifacts_by_evidence(&meada.db, &evidence.id)
            .await
            .unwrap();
    assert!(artifacts.iter().all(|artifact| artifact.artifact_group.as_str() != "EMAIL"));
}

#[tokio::test]
async fn dispatch_skips_disabled_metadata_extractor() {
    let meada = setup_meada().await;

    let case = meada::db::cases::create_case(
        &meada.db,
        CreateCaseInput {
            name: "metadata-disabled-test".to_string(),
            description: None,
            metadata: serde_json::json!({
                "extractors": {
                    "metadata": { "enabled": false }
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

    let content = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
    let hash = ContentHash::from_bytes(&content);
    let storage_key = format!("blobs/{}", hash.sha256);
    meada
        .storage
        .store(&storage_key, &content)
        .await
        .unwrap();

    let evidence = meada::db::evidences::create_evidence(
        &meada.db,
        CreateEvidenceInput {
            case_id: case.id.clone(),
            parent_evidence_id: None,
            source_id: source.id.clone(),
            source_key: "photo.jpg".to_string(),
            hash,
            storage: Some(meada::core::StorageRef {
                key: storage_key,
                size: content.len() as u64,
                content_type: Some("image/jpeg".to_string()),
            }),
            local_path: None,
            mime_type: Some("image/jpeg".to_string()),
            size: content.len() as u64,
            properties: serde_json::json!({}),
            collected_at: chrono::Utc::now(),
            body_text: None,
        },
    )
    .await
    .unwrap();

    meada
        .bus
        .publish(DispatchEvidenceMessage(DispatchEvidencePayload {
            case_id: record_id_to_string(&case.id),
            evidence_id: record_id_to_string(&evidence.id),
            parent_evidence_id: None,
        }))
        .await
        .unwrap();

    time::sleep(Duration::from_secs(2)).await;

    let primary_run = meada::db::extractor_runs::get_extractor_run_by_key(
        &meada.db,
        &case.id,
        &evidence.id,
        ExtractorKind::Primary.as_str(),
    )
    .await
    .unwrap()
    .expect("primary extractor run");

    assert_eq!(primary_run.status, ExtractorRunStatus::Skipped);

    let metadata_run = meada::db::extractor_runs::get_extractor_run_by_key(
        &meada.db,
        &case.id,
        &evidence.id,
        ExtractorKind::Metadata.as_str(),
    )
    .await
    .unwrap();

    assert!(metadata_run.is_none());
}
