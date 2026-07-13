use std::process::Command;
use std::time::Duration;

use chrono::Utc;
use meada_core::{
    ArtifactGroup, ArtifactValue, ContentHash, CreateArtifactInput, CreateCaseInput,
    CreateEvidenceInput, CreateSourceInput, MetadataTagEntry, MetadataValue, SourceConfig,
};
use meada_db::{DbConfig, artifacts, cases, connect, evidences, sources};
use meada_worker::record_id_to_string;
use tokio::fs;

async fn run_explore_json(data_dir: &std::path::Path, args: &[&str]) -> serde_json::Value {
    let mut output = None;
    for _ in 0..50 {
        let mut command = Command::new(env!("CARGO_BIN_EXE_meada"));
        command.args(["explore", "--data-dir", &data_dir.to_string_lossy(), "--no-serve-ui"]);
        command.args(args);
        let attempt = command.output().expect("failed to run meada explore");

        if attempt.status.success() {
            output = Some(attempt);
            break;
        }

        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    let output = output.expect("explore command never succeeded opening persisted db");
    serde_json::from_slice(&output.stdout).expect("stdout must be valid json")
}

#[tokio::test]
async fn explore_cases_json_reads_persisted_db() {
    let data_dir = std::env::temp_dir().join(format!("meada-explore-test-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(data_dir.join("db")).await.unwrap();

    {
        let db = connect(&DbConfig::filesystem(data_dir.join("db")))
            .await
            .unwrap();
        cases::create_case(
            &db,
            CreateCaseInput {
                name: "explore-test".to_string(),
                description: None,
                metadata: serde_json::json!({}),
            },
        )
        .await
        .unwrap();
    }

    let cases: Vec<serde_json::Value> = serde_json::from_value(
        run_explore_json(&data_dir, &["cases", "--json"]).await,
    )
    .expect("stdout must be valid json array");
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0]["name"], "explore-test");

    let _ = fs::remove_dir_all(&data_dir).await;
}

#[tokio::test]
async fn explore_evidence_json_includes_content_fields() {
    let data_dir = std::env::temp_dir().join(format!("meada-explore-test-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(data_dir.join("db")).await.unwrap();

    let evidence_id = {
        let db = connect(&DbConfig::filesystem(data_dir.join("db")))
            .await
            .unwrap();
        let case = cases::create_case(
            &db,
            CreateCaseInput {
                name: "explore-evidence-test".to_string(),
                description: None,
                metadata: serde_json::json!({}),
            },
        )
        .await
        .unwrap();
        let source = sources::create_source(
            &db,
            CreateSourceInput {
                case_id: case.id.clone(),
                name: "folder".to_string(),
                config: SourceConfig::folder("/tmp"),
                enabled: true,
                schedule: None,
            },
        )
        .await
        .unwrap();
        let evidence = evidences::create_evidence(
            &db,
            CreateEvidenceInput {
                case_id: case.id,
                parent_evidence_id: None,
                source_id: source.id,
                source_key: "/tmp/example.txt".to_string(),
                hash: ContentHash::from_bytes(b"hello"),
                storage: None,
                local_path: Some("/tmp/example.txt".to_string()),
                mime_type: Some("text/plain".to_string()),
                size: 5,
                properties: serde_json::json!({ "kind": "file" }),
                collected_at: Utc::now(),
                body_text: None,
            },
        )
        .await
        .unwrap();
        record_id_to_string(&evidence.id)
    };

    let detail = run_explore_json(
        &data_dir,
        &["evidence", &evidence_id, "--json"],
    )
    .await;

    assert_eq!(detail["local_path"], "/tmp/example.txt");
    assert_eq!(detail["storage_key"], serde_json::Value::Null);
    assert_eq!(detail["hash_md5"], ContentHash::from_bytes(b"hello").md5);
    assert_eq!(detail["hash_sha1"], ContentHash::from_bytes(b"hello").sha1);
    assert_eq!(detail["properties"]["kind"], "file");

    let _ = fs::remove_dir_all(&data_dir).await;
}

#[tokio::test]
async fn explore_artifacts_json_lists_by_evidence() {
    let data_dir = std::env::temp_dir().join(format!("meada-explore-test-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(data_dir.join("db")).await.unwrap();

    let (evidence_id, artifact_id) = {
        let db = connect(&DbConfig::filesystem(data_dir.join("db")))
            .await
            .unwrap();
        let case = cases::create_case(
            &db,
            CreateCaseInput {
                name: "explore-artifact-test".to_string(),
                description: None,
                metadata: serde_json::json!({}),
            },
        )
        .await
        .unwrap();
        let source = sources::create_source(
            &db,
            CreateSourceInput {
                case_id: case.id.clone(),
                name: "folder".to_string(),
                config: SourceConfig::folder("/tmp"),
                enabled: true,
                schedule: None,
            },
        )
        .await
        .unwrap();
        let evidence = evidences::create_evidence(
            &db,
            CreateEvidenceInput {
                case_id: case.id.clone(),
                parent_evidence_id: None,
                source_id: source.id,
                source_key: "/tmp/photo.jpg".to_string(),
                hash: ContentHash::from_bytes(b"photo"),
                storage: None,
                local_path: Some("/tmp/photo.jpg".to_string()),
                mime_type: Some("image/jpeg".to_string()),
                size: 1024,
                properties: serde_json::json!({ "kind": "file" }),
                collected_at: Utc::now(),
                body_text: None,
            },
        )
        .await
        .unwrap();
        let artifact = artifacts::create_artifact(
            &db,
            CreateArtifactInput {
                case_id: case.id,
                evidence_id: evidence.id.clone(),
                artifact_group: ArtifactGroup::new("METADATA"),
                value: ArtifactValue::metadata({
                    let mut tags = std::collections::HashMap::new();
                    tags.insert(
                        "Title".to_string(),
                        MetadataTagEntry {
                            value: "sunset".to_string(),
                            group: "EXIF".to_string(),
                        },
                    );
                    MetadataValue { tags }
                }),
                properties: serde_json::json!({}),
            },
        )
        .await
        .unwrap();
        (
            record_id_to_string(&evidence.id),
            record_id_to_string(&artifact.id),
        )
    };

    let artifacts: Vec<serde_json::Value> = serde_json::from_value(
        run_explore_json(
            &data_dir,
            &["artifacts", "--evidence", &evidence_id, "--json"],
        )
        .await,
    )
    .expect("stdout must be valid json array");
    assert_eq!(artifacts.len(), 1);
    assert_eq!(artifacts[0]["artifact_key"], "metadata:full");
    assert_eq!(artifacts[0]["artifact_group"], "METADATA");

    let detail = run_explore_json(&data_dir, &["artifact", &artifact_id, "--json"]).await;
    assert_eq!(detail["artifact_key"], "metadata:full");
    assert_eq!(detail["value"]["tags"]["Title"]["value"], "sunset");
    assert_eq!(detail["value"]["tags"]["Title"]["group"], "EXIF");

    let _ = fs::remove_dir_all(&data_dir).await;
}
