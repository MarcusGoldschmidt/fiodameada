use std::time::Duration;

use meada::bus::SurrealBusConfig;
use meada::core::{
    ArtifactValue, ContentHash, CreateCaseInput, CreateEvidenceInput, CreateSourceInput,
    DispatchEvidencePayload, ExtractorKind, ExtractorRunStatus, SourceConfig,
};
use meada::{BusConfig, DbConfig, MeadaConfig, MessageBus, StorageConfig, WorkerConfig};
use meada_worker::{record_id_to_string, DispatchEvidenceMessage};
use tokio::time;

fn text_with_cpf() -> Vec<u8> {
    b"contato joao@example.com cpf 123.456.789-09".to_vec()
}

#[tokio::test]
async fn regex_extractor_runs_on_text_plain_evidence() {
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
            name: "regex-worker-test".to_string(),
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

    let content = text_with_cpf();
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

    let artifacts =
        meada::db::artifacts::list_artifacts_by_evidence(&meada.db, &evidence.id)
            .await
            .unwrap();

    let cpf = artifacts
        .iter()
        .find(|artifact| artifact.artifact_group.as_str() == "CPF")
        .expect("cpf artifact");

    let ArtifactValue::RegexMatches { data } = &*cpf.value else {
        panic!("expected regex artifact");
    };
    assert_eq!(data.matches[0].raw, "123.456.789-09");
}

#[tokio::test]
async fn pdf_extractor_emits_text_child_and_regex_runs() {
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
            name: "pdf-regex-worker-test".to_string(),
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
    let mut content = pdf.to_vec();
    content.extend_from_slice(b"\nextra cpf 123.456.789-09");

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
            source_key: "doc.pdf".to_string(),
            hash,
            storage: Some(meada::core::StorageRef {
                key: storage_key,
                size: content.len() as u64,
                content_type: Some("application/pdf".to_string()),
            }),
            local_path: None,
            mime_type: Some("application/pdf".to_string()),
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

    time::sleep(Duration::from_secs(5)).await;

    let pdf_run = meada::db::extractor_runs::get_extractor_run_by_key(
        &meada.db,
        &case.id,
        &evidence.id,
        ExtractorKind::Primary.as_str(),
    )
    .await
    .unwrap()
    .expect("primary extractor run on pdf");
    assert_eq!(pdf_run.status, ExtractorRunStatus::Completed);

    let metadata_run = meada::db::extractor_runs::get_extractor_run_by_key(
        &meada.db,
        &case.id,
        &evidence.id,
        ExtractorKind::Metadata.as_str(),
    )
    .await
    .unwrap();
    assert!(metadata_run.is_none());

    let legacy_pdf_run = meada::db::extractor_runs::get_extractor_run_by_key(
        &meada.db,
        &case.id,
        &evidence.id,
        ExtractorKind::Pdf.as_str(),
    )
    .await
    .unwrap();
    assert!(legacy_pdf_run.is_none());

    let children = meada::db::evidences::list_evidences_by_parent(&meada.db, &evidence.id)
        .await
        .unwrap();
    let text_child = children
        .iter()
        .find(|child| child.source_key.ends_with("::text"))
        .expect("text child evidence");

    let text_primary_run = meada::db::extractor_runs::get_extractor_run_by_key(
        &meada.db,
        &case.id,
        &text_child.id,
        ExtractorKind::Primary.as_str(),
    )
    .await
    .unwrap();
    assert!(text_primary_run.is_some());
}
