use std::io::{Cursor, Write};
use std::time::Duration;

use meada::bus::SurrealBusConfig;
use meada::core::{
    ArtifactValue, ContentHash, CreateCaseInput, CreateEvidenceInput, CreateSourceInput,
    DispatchEvidencePayload, ExtractorKind, ExtractorRunStatus, MIME_DOCX, SourceConfig,
};
use meada::{BusConfig, DbConfig, MeadaConfig, MessageBus, StorageConfig, WorkerConfig};
use meada_worker::{record_id_to_string, DispatchEvidenceMessage};
use tokio::time;
use zip::write::SimpleFileOptions;
use zip::{ZipWriter, write::FileOptions};

fn build_docx(document_xml: &str) -> Vec<u8> {
    let mut buffer = Vec::new();
    {
        let mut zip = ZipWriter::new(Cursor::new(&mut buffer));
        let options: FileOptions<'_, ()> = SimpleFileOptions::default();
        zip.start_file("word/document.xml", options).unwrap();
        zip.write_all(document_xml.as_bytes()).unwrap();
        zip.finish().unwrap();
    }
    buffer
}

#[tokio::test]
async fn office_extractor_emits_text_child_and_regex_runs() {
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
            name: "office-regex-worker-test".to_string(),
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

    let xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    <w:p><w:r><w:t>Contact cpf 987.654.321-00</w:t></w:r></w:p>
  </w:body>
</w:document>"#;
    let content = build_docx(xml);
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
            source_key: "docs/report.docx".to_string(),
            hash,
            storage: Some(meada::core::StorageRef {
                key: storage_key,
                size: content.len() as u64,
                content_type: Some(MIME_DOCX.to_string()),
            }),
            local_path: None,
            mime_type: Some(MIME_DOCX.to_string()),
            size: content.len() as u64,
            properties: serde_json::json!({ "extension": "docx" }),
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

    let office_run = meada::db::extractor_runs::get_extractor_run_by_key(
        &meada.db,
        &case.id,
        &evidence.id,
        ExtractorKind::Office.as_str(),
    )
    .await
    .unwrap()
    .expect("office extractor run");

    assert_eq!(office_run.status, ExtractorRunStatus::Completed);

    let parent_artifacts =
        meada::db::artifacts::list_artifacts_by_evidence(&meada.db, &evidence.id)
            .await
            .unwrap();

    let office_artifact = parent_artifacts
        .iter()
        .find(|artifact| artifact.artifact_key == "office:document")
        .expect("office document artifact on parent evidence");

    let ArtifactValue::OfficeDocument { data } = &*office_artifact.value else {
        panic!("expected office document artifact");
    };
    assert_eq!(data.paragraphs.len(), 1);

    let children = meada::db::evidences::list_evidences_by_parent(&meada.db, &evidence.id)
        .await
        .unwrap();

    let text_child = children
        .iter()
        .find(|child| child.source_key.ends_with("::text"))
        .expect("office text derivative");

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
    .expect("primary run on office text child");

    assert_eq!(text_primary_run.status, ExtractorRunStatus::Completed);

    let text_artifacts =
        meada::db::artifacts::list_artifacts_by_evidence(&meada.db, &text_child.id)
            .await
            .unwrap();

    let cpf = text_artifacts
        .iter()
        .find(|artifact| artifact.artifact_group.as_str() == "CPF")
        .expect("cpf artifact from regex on office text");

    let ArtifactValue::RegexMatches { data } = &*cpf.value else {
        panic!("expected regex artifact");
    };
    assert_eq!(data.matches[0].raw, "987.654.321-00");
}
