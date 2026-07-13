use std::time::Duration;

use image::{ImageBuffer, Rgb};
use meada::bus::SurrealBusConfig;
use meada::core::{
    ArtifactValue, ContentHash, CreateCaseInput, CreateEvidenceInput, CreateSourceInput,
    DispatchEvidencePayload, ExtractorKind, ExtractorRunStatus, SourceConfig,
};
use meada::{BusConfig, DbConfig, MeadaConfig, MessageBus, StorageConfig, WorkerConfig};
use meada_worker::{record_id_to_string, DispatchEvidenceMessage};
use tokio::time;

fn minimal_png_bytes() -> Vec<u8> {
    let img: ImageBuffer<Rgb<u8>, Vec<u8>> =
        ImageBuffer::from_fn(8, 8, |x, y| {
            if x + y < 4 {
                Rgb([255, 255, 255])
            } else {
                Rgb([0, 0, 0])
            }
        });
    let mut bytes = Vec::new();
    img.write_to(
        &mut std::io::Cursor::new(&mut bytes),
        image::ImageFormat::Png,
    )
    .expect("encode png");
    bytes
}

fn text_with_cpf() -> String {
    "contato joao@example.com cpf 123.456.789-09".to_string()
}

#[tokio::test]
async fn ocr_extractor_emits_text_child_and_regex_runs() {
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
            name: "ocr-regex-worker-test".to_string(),
            description: None,
            metadata: serde_json::json!({
                "extractors": {
                    "ocr": {
                        "mock_text": text_with_cpf()
                    }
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

    let content = minimal_png_bytes();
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
            source_key: "scan.png".to_string(),
            hash,
            storage: Some(meada::core::StorageRef {
                key: storage_key,
                size: content.len() as u64,
                content_type: Some("image/png".to_string()),
            }),
            local_path: None,
            mime_type: Some("image/png".to_string()),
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

    let ocr_run = meada::db::extractor_runs::get_extractor_run_by_key(
        &meada.db,
        &case.id,
        &evidence.id,
        ExtractorKind::Ocr.as_str(),
    )
    .await
    .unwrap()
    .expect("ocr extractor run");

    assert_eq!(ocr_run.status, ExtractorRunStatus::Completed);

    let children = meada::db::evidences::list_evidences_by_parent(&meada.db, &evidence.id)
        .await
        .unwrap();

    let text_child = children
        .iter()
        .find(|child| child.source_key.ends_with("::text"))
        .expect("ocr text derivative");

    assert_eq!(text_child.mime_type.as_deref(), Some("text/plain; charset=utf-8"));

    time::sleep(Duration::from_secs(3)).await;

    let text_primary_run = meada::db::extractor_runs::get_extractor_run_by_key(
        &meada.db,
        &case.id,
        &text_child.id,
        ExtractorKind::Primary.as_str(),
    )
    .await
    .unwrap()
    .expect("primary run on ocr text child");

    assert_eq!(text_primary_run.status, ExtractorRunStatus::Completed);

    let artifacts =
        meada::db::artifacts::list_artifacts_by_evidence(&meada.db, &text_child.id)
            .await
            .unwrap();

    let cpf = artifacts
        .iter()
        .find(|artifact| artifact.artifact_group.as_str() == "CPF")
        .expect("cpf artifact from regex on ocr text");

    let ArtifactValue::RegexMatches { data } = &*cpf.value else {
        panic!("expected regex artifact");
    };
    assert_eq!(data.matches[0].raw, "123.456.789-09");
}
