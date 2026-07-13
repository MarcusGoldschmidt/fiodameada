use std::process::Command;
use std::time::Duration;

use tempfile::TempDir;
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
async fn run_config_mode_starts_enabled_sources() {
    let data_root = TempDir::new().expect("tempdir");
    let data_dir = data_root.path().join("db-root");
    let source_a = data_root.path().join("source-a");
    let source_b = data_root.path().join("source-b");
    fs::create_dir_all(&source_a).await.expect("mkdir a");
    fs::create_dir_all(&source_b).await.expect("mkdir b");
    fs::write(source_a.join("file.txt"), "hello").await.expect("write");
    fs::write(source_b.join("file.txt"), "world").await.expect("write");

    let config_path = data_root.path().join("case.yaml");
    let yaml = format!(
        r#"
case:
  name: yaml-case
sources:
  - name: src-a
    kind: folder
    path: {}
    enabled: true
  - name: src-b
    kind: folder
    path: {}
    enabled: true
  - name: disabled
    kind: folder
    path: {}
    enabled: false
"#,
        source_a.display(),
        source_b.display(),
        source_a.display()
    );
    fs::write(&config_path, yaml).await.expect("write config");

    let output = Command::new(env!("CARGO_BIN_EXE_meada"))
        .args([
            "run",
            "--config",
            &config_path.to_string_lossy(),
            "--data-dir",
            &data_dir.to_string_lossy(),
            "--no-tui",
            "--no-serve-ui",
        ])
        .output()
        .expect("run meada");

    assert!(
        output.status.success(),
        "run failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let cases_json = run_explore_json(&data_dir, &["cases", "--json"]).await;
    assert_eq!(cases_json.as_array().map(|a| a.len()), Some(1));
    assert_eq!(cases_json[0]["name"], "yaml-case");

    let sources_json = run_explore_json(&data_dir, &["sources", "--json"]).await;
    assert_eq!(sources_json.as_array().map(|a| a.len()), Some(3));

    let names: Vec<_> = sources_json
        .as_array()
        .expect("sources array")
        .iter()
        .map(|s| s["name"].as_str().expect("name"))
        .collect();
    assert!(names.contains(&"src-a"));
    assert!(names.contains(&"src-b"));
    assert!(names.contains(&"disabled"));
}
