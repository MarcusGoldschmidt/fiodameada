use std::time::Duration;

use meada::bus::SurrealBusConfig;
use meada::core::{
    ContentHash, CreateCaseInput, CreateEvidenceInput, CreateSourceInput, DispatchEvidencePayload,
    ExtractorKind, ExtractorRunStatus, SourceConfig,
};
use meada::{BusConfig, DbConfig, MeadaConfig, MessageBus, StorageConfig, WorkerConfig};
use meada_worker::{record_id_to_string, DispatchEvidenceMessage};
use tokio::time;

#[tokio::test]
async fn derived_evidence_triggers_dispatch_and_child_extraction() {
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

    let case = meada::db::cases::create_case(
        &meada.db,
        CreateCaseInput {
            name: "derived-worker-test".to_string(),
            description: None,
            metadata: serde_json::json!({}),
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

    let parent_content = b"parent blob for derived child";
    let parent_hash = ContentHash::from_bytes(parent_content);
    let parent_storage_key = format!("blobs/{}", parent_hash.sha256);
    meada
        .storage
        .store(&parent_storage_key, parent_content.as_slice())
        .await
        .unwrap();

    let parent = meada::db::evidences::create_evidence(
        &meada.db,
        CreateEvidenceInput {
            case_id: case.id.clone(),
            parent_evidence_id: None,
            source_id: source.id.clone(),
            source_key: "container.bin".to_string(),
            hash: parent_hash,
            storage: Some(meada::core::StorageRef {
                key: parent_storage_key,
                size: parent_content.len() as u64,
                content_type: Some("application/x-derived-test-parent".to_string()),
            }),
            local_path: None,
            mime_type: Some("application/x-derived-test-parent".to_string()),
            size: parent_content.len() as u64,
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
            evidence_id: record_id_to_string(&parent.id),
            parent_evidence_id: None,
        }))
        .await
        .unwrap();

    let deadline = time::Instant::now() + Duration::from_secs(15);

    let child = loop {
        let mut response = meada
            .db
            .query("SELECT * FROM evidence WHERE source_key = $source_key")
            .bind(surrealdb::types::object! {
                source_key: "container.bin::child.txt",
            })
            .await
            .unwrap();

        let evidences: Vec<meada::core::Evidence> = response.take(0).unwrap();
        if let Some(child) = evidences.into_iter().next() {
            break child;
        }

        assert!(
            time::Instant::now() < deadline,
            "derived child evidence never created"
        );
        time::sleep(Duration::from_millis(50)).await;
    };

    assert_eq!(child.parent_evidence_id, Some(parent.id.clone()));
    assert_eq!(child.root_evidence_id, Some(parent.id.clone()));
    assert_eq!(child.mime_type.as_deref(), Some("text/plain"));
    assert!(child.storage_key.is_some());

    let parent_run = loop {
        if let Some(run) = meada::db::extractor_runs::get_extractor_run_by_key(
            &meada.db,
            &case.id,
            &parent.id,
            ExtractorKind::DerivedTest.as_str(),
        )
        .await
        .unwrap()
        {
            if run.status == ExtractorRunStatus::Completed {
                break run;
            }
        }

        assert!(
            time::Instant::now() < deadline,
            "parent derived-test extractor run never completed"
        );
        time::sleep(Duration::from_millis(50)).await;
    };
    assert_eq!(parent_run.extractor_kind, "derived-test");

    let child_run = loop {
        if let Some(run) = meada::db::extractor_runs::get_extractor_run_by_key(
            &meada.db,
            &case.id,
            &child.id,
            ExtractorKind::Primary.as_str(),
        )
        .await
        .unwrap()
        {
            if run.status == ExtractorRunStatus::Completed {
                break run;
            }
        }

        assert!(
            time::Instant::now() < deadline,
            "child primary extractor run never completed"
        );
        time::sleep(Duration::from_millis(50)).await;
    };
    assert_eq!(child_run.extractor_kind, "primary");
    assert!(child_run.artifacts_count >= 1);
}
