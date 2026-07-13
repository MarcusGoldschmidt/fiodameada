use std::time::Duration;

use meada::bus::SurrealBusConfig;
use meada::core::{
    ArtifactValue, ContentHash, CreateCaseInput, CreateEvidenceInput, CreateSourceInput,
    DispatchEvidencePayload, ExtractorKind, ExtractorRunStatus, MIME_CSV, SourceConfig,
};
use meada::{BusConfig, DbConfig, MeadaConfig, MessageBus, StorageConfig, WorkerConfig};
use meada_worker::{record_id_to_string, DispatchEvidenceMessage};
use tokio::time;

#[tokio::test]
async fn spreadsheet_extractor_emits_text_child_and_regex_runs() {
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
            name: "spreadsheet-regex-worker-test".to_string(),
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

    let csv = b"name,cpf\nJane,987.654.321-00\n";
    let content = csv.to_vec();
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
            source_key: "data/contacts.csv".to_string(),
            hash,
            storage: Some(meada::core::StorageRef {
                key: storage_key,
                size: content.len() as u64,
                content_type: Some(MIME_CSV.to_string()),
            }),
            local_path: None,
            mime_type: Some(MIME_CSV.to_string()),
            size: content.len() as u64,
            properties: serde_json::json!({ "extension": "csv" }),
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

    let spreadsheet_run = meada::db::extractor_runs::get_extractor_run_by_key(
        &meada.db,
        &case.id,
        &evidence.id,
        ExtractorKind::Spreadsheet.as_str(),
    )
    .await
    .unwrap()
    .expect("spreadsheet extractor run");

    assert_eq!(spreadsheet_run.status, ExtractorRunStatus::Completed);

    let parent_artifacts =
        meada::db::artifacts::list_artifacts_by_evidence(&meada.db, &evidence.id)
            .await
            .unwrap();

    let spreadsheet_artifact = parent_artifacts
        .iter()
        .find(|artifact| artifact.artifact_key == "spreadsheet:document")
        .expect("spreadsheet document artifact on parent evidence");

    let ArtifactValue::SpreadsheetDocument { data } = &*spreadsheet_artifact.value else {
        panic!("expected spreadsheet document artifact");
    };
    assert_eq!(data.sheets.len(), 1);

    let children = meada::db::evidences::list_evidences_by_parent(&meada.db, &evidence.id)
        .await
        .unwrap();

    let text_child = children
        .iter()
        .find(|child| child.source_key.ends_with("::text"))
        .expect("spreadsheet text derivative");

    assert_eq!(
        text_child.mime_type.as_deref(),
        Some("text/plain; charset=utf-8")
    );

    time::sleep(Duration::from_secs(3)).await;

    let text_primary_run = meada::db::extractor_runs::get_extractor_run_by_key(
        &meada.db,
        &case.id,
        &text_child.id,
        ExtractorKind::Primary.as_str(),
    )
    .await
    .unwrap()
    .expect("primary run on spreadsheet text child");

    assert_eq!(text_primary_run.status, ExtractorRunStatus::Completed);

    let text_artifacts =
        meada::db::artifacts::list_artifacts_by_evidence(&meada.db, &text_child.id)
            .await
            .unwrap();

    let cpf = text_artifacts
        .iter()
        .find(|artifact| artifact.artifact_group.as_str() == "CPF")
        .expect("cpf artifact from regex on spreadsheet text");

    let ArtifactValue::RegexMatches { data } = &*cpf.value else {
        panic!("expected regex artifact");
    };
    assert_eq!(data.matches[0].raw, "987.654.321-00");
}
