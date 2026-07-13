use std::time::Duration;

use meada::bus::SurrealBusConfig;
use meada::core::{
    ArtifactValue, CreateCaseInput, CreateSourceInput, ExtractorKind, ExtractorRunStatus,
    LoaderRunStatus, SourceConfig, StartLoaderRunPayload,
};
use meada::{BusConfig, DbConfig, MeadaConfig, MessageBus, StorageConfig, WorkerConfig};
use meada_worker::{StartLoaderRunMessage, record_id_to_string};
use tokio::fs;

fn build_test_pdf(title: &str, author: &str) -> Vec<u8> {
    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = vec![0usize];

    let objects = [
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n",
        "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n",
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>\nendobj\n",
        &format!("4 0 obj\n<< /Title ({title}) /Author ({author}) >>\nendobj\n"),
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
async fn folder_loader_end_to_end() {
    let temp_dir = tempfile::tempdir().unwrap();
    let root = temp_dir.path();

    fs::create_dir(root.join("subdir")).await.unwrap();
    fs::write(root.join("subdir").join("file.txt"), b"hello from subdir")
        .await
        .unwrap();
    fs::write(
        root.join("root.pdf"),
        build_test_pdf("Root Document", "Test Author"),
    )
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
            name: "load-test".to_string(),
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
    let run = loop {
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
                break run;
            }
        }

        assert!(
            tokio::time::Instant::now() < deadline,
            "loader run never completed"
        );

        tokio::time::sleep(Duration::from_millis(50)).await;
    };

    assert_eq!(run.status, LoaderRunStatus::Completed);

    let active = meada::db::loader_paginations::count_active_loader_paginations(
        &meada.db,
        &run.id,
    )
    .await
    .unwrap();
    assert_eq!(active, 0);

    let mut response = meada
        .db
        .query("SELECT * FROM evidence WHERE source_id = $source_id")
        .bind(surrealdb::types::object! {
            source_id: source.id.clone(),
        })
        .await
        .unwrap();

    let evidences: Vec<meada::core::Evidence> = response.take(0).unwrap();
    let file_evidences: Vec<_> = evidences
        .iter()
        .filter(|e| e.source_key.ends_with("file.txt") || e.source_key.ends_with("root.pdf"))
        .collect();

    assert!(
        file_evidences.len() >= 2,
        "expected evidences for file.txt and root.pdf, got {:?}",
        evidences
            .iter()
            .map(|e| &e.source_key)
            .collect::<Vec<_>>()
    );

    for evidence in &file_evidences {
        if evidence.size > 0 {
            assert!(evidence.local_path.is_some());
            assert!(evidence.storage_key.is_none());
            assert!(tokio::fs::metadata(evidence.local_path.as_ref().unwrap())
                .await
                .is_ok());
        }
    }

    let pdf_evidence = file_evidences
        .iter()
        .find(|e| e.source_key.ends_with("root.pdf"))
        .expect("root.pdf evidence");

    let extract_deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    let pdf_artifact = loop {
        let artifacts =
            meada::db::artifacts::list_artifacts_by_evidence(&meada.db, &pdf_evidence.id)
                .await
                .unwrap();

        if let Some(artifact) = artifacts
            .into_iter()
            .find(|a| a.artifact_key == "metadata:full")
        {
            break artifact;
        }

        assert!(
            tokio::time::Instant::now() < extract_deadline,
            "metadata artifact never created"
        );

        tokio::time::sleep(Duration::from_millis(50)).await;
    };

    let ArtifactValue::Metadata { data: meta } = &*pdf_artifact.value else {
        panic!("expected metadata artifact");
    };
    let title = meta.tags.get("Title").expect("Title tag");
    assert_eq!(title.value, "Root Document");
    assert_eq!(title.group, "PDF");
    let author = meta.tags.get("Author").expect("Author tag");
    assert_eq!(author.value, "Test Author");
    assert_eq!(author.group, "PDF");

    let extractor_run = meada::db::extractor_runs::get_extractor_run_by_key(
        &meada.db,
        &case.id,
        &pdf_evidence.id,
        ExtractorKind::Metadata.as_str(),
    )
    .await
    .unwrap()
    .expect("extractor run for root.pdf");

    assert_eq!(extractor_run.status, ExtractorRunStatus::Completed);
    assert_eq!(extractor_run.extractor_kind, "metadata");
    assert!(extractor_run.artifacts_count >= 1);
    assert!(extractor_run.job_id.is_some());
    assert!(extractor_run.started_at.is_some());
    assert!(extractor_run.finished_at.is_some());
}
