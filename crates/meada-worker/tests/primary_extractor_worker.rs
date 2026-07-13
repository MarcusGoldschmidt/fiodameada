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
async fn pdf_evidence_generates_single_primary_extractor_run() {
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
            name: "primary-single-run-test".to_string(),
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

    let pdf = include_bytes!("../../extractors/pdf-extractor/tests/fixtures/minimal.pdf");
    let hash = ContentHash::from_bytes(pdf);
    let storage_key = format!("blobs/{}", hash.sha256);
    meada
        .storage
        .store(&storage_key, pdf)
        .await
        .unwrap();

    let evidence = meada::db::evidences::create_evidence(
        &meada.db,
        CreateEvidenceInput {
            case_id: case.id.clone(),
            parent_evidence_id: None,
            source_id: source.id.clone(),
            source_key: "doc.pdf".to_string(),
            hash,
            storage: Some(meada::core::StorageRef {
                key: storage_key,
                size: pdf.len() as u64,
                content_type: Some("application/pdf".to_string()),
            }),
            local_path: None,
            mime_type: Some("application/pdf".to_string()),
            size: pdf.len() as u64,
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

    time::sleep(Duration::from_secs(3)).await;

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

    for legacy_kind in [
        ExtractorKind::Metadata,
        ExtractorKind::Pdf,
        ExtractorKind::Regex,
        ExtractorKind::Archive,
    ] {
        let legacy_run = meada::db::extractor_runs::get_extractor_run_by_key(
            &meada.db,
            &case.id,
            &evidence.id,
            legacy_kind.as_str(),
        )
        .await
        .unwrap();
        assert!(
            legacy_run.is_none(),
            "unexpected legacy extractor run for {}",
            legacy_kind
        );
    }
}
