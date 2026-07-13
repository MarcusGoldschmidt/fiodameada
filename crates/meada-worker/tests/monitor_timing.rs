use std::time::Duration;

use meada::bus::SurrealBusConfig;
use meada::core::{
    CreateCaseInput, CreateSourceInput, ExtractorKind, ExtractorRunStatus, LoaderRunStatus,
    SourceConfig, StartLoaderRunPayload,
};
use meada::{BusConfig, DbConfig, MeadaConfig, MessageBus, StorageConfig, WorkerConfig};
use meada_api::case_status;
use meada_api::monitor::source_monitor_info;
use meada_worker::{StartLoaderRunMessage, record_id_to_string};
use tokio::fs;

fn build_test_pdf(title: &str) -> Vec<u8> {
    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = vec![0usize];

    let objects = [
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n",
        "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n",
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>\nendobj\n",
        &format!("4 0 obj\n<< /Title ({title}) >>\nendobj\n"),
    ];

    for object in &objects {
        offsets.push(pdf.len());
        pdf.push_str(object);
    }

    let xref_start = pdf.len();
    pdf.push_str("xref\n");
    pdf.push_str(&format!("0 {}\n", offsets.len()));
    pdf.push_str("0000000000 65535 f \n");
    for offset in &offsets[1..] {
        pdf.push_str(&format!("{offset:010} 00000 n \n"));
    }
    pdf.push_str("trailer\n");
    pdf.push_str(&format!(
        "<< /Size {} /Root 1 0 R /Info 4 0 R >>\n",
        offsets.len()
    ));
    pdf.push_str("startxref\n");
    pdf.push_str(&format!("{xref_start}\n"));
    pdf.push_str("%%EOF\n");

    pdf.into_bytes()
}

#[tokio::test]
async fn monitor_reports_avg_timing_by_type() {
    let temp_dir = tempfile::tempdir().unwrap();
    let root = temp_dir.path();

    fs::write(root.join("sample.pdf"), build_test_pdf("Sample"))
        .await
        .unwrap();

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
            name: "timing-test".to_string(),
            description: None,
            metadata: serde_json::json!({}),
        },
    )
    .await
    .unwrap();

    meada
        .register_workers(WorkerConfig {
            default_max_attempts: 3,
            ..Default::default()
        })
        .await
        .unwrap();

    let source = meada::db::sources::create_source(
        &meada.db,
        CreateSourceInput {
            case_id: case.id.clone(),
            name: "folder-source".to_string(),
            config: SourceConfig::Folder {
                path: root.to_string_lossy().into_owned(),
                copy_blobs: false,
            },
            enabled: true,
            schedule: None,
        },
    )
    .await
    .unwrap();

    meada
        .bus
        .publish(StartLoaderRunMessage(StartLoaderRunPayload {
            case_id: record_id_to_string(&case.id),
            source_id: record_id_to_string(&source.id),
        }))
        .await
        .unwrap();

    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    loop {
        let mut response = meada
            .db
            .query(
                "SELECT * FROM loader_run WHERE source_id = $source_id ORDER BY created_at DESC LIMIT 1",
            )
            .bind(surrealdb::types::object! {
                source_id: source.id.clone(),
            })
            .await
            .unwrap();

        let runs: Vec<meada::core::LoaderRun> = response.take(0).unwrap();
        if let Some(run) = runs.into_iter().next() {
            if run.status == LoaderRunStatus::Completed {
                break;
            }
        }

        assert!(
            tokio::time::Instant::now() < deadline,
            "loader run never completed"
        );

        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    let mut response = meada
        .db
        .query("SELECT * FROM evidence WHERE source_id = $source_id")
        .bind(surrealdb::types::object! {
            source_id: source.id.clone(),
        })
        .await
        .unwrap();

    let evidences: Vec<meada::core::Evidence> = response.take(0).unwrap();
    let evidence = evidences
        .iter()
        .find(|e| e.source_key.ends_with("sample.pdf"))
        .expect("sample.pdf evidence");

    let extract_deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    loop {
        let extractor_run = meada::db::extractor_runs::get_extractor_run_by_key(
            &meada.db,
            &case.id,
            &evidence.id,
            ExtractorKind::Metadata.as_str(),
        )
        .await
        .unwrap();

        if extractor_run
            .as_ref()
            .is_some_and(|run| run.status == ExtractorRunStatus::Completed)
        {
            break;
        }

        assert!(
            tokio::time::Instant::now() < extract_deadline,
            "metadata extractor never completed"
        );

        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    let status = case_status(&meada.db, &case.id).await.unwrap();

    let folder_timing = status
        .loader_timings
        .iter()
        .find(|entry| entry.kind == "folder")
        .expect("folder loader timing");
    assert!(folder_timing.count > 0);
    assert!(folder_timing.avg_duration_ms > 0);
    assert!(folder_timing.count_last_hour > 0);

    let metadata_timing = status
        .extractor_timings
        .iter()
        .find(|entry| entry.kind == "metadata")
        .expect("metadata extractor timing");
    assert!(metadata_timing.count > 0);
    assert!(metadata_timing.avg_duration_ms > 0);
    assert!(metadata_timing.count_last_hour > 0);

    let monitor_source = source_monitor_info(&source);
    assert_eq!(monitor_source.label, "folder");
}
