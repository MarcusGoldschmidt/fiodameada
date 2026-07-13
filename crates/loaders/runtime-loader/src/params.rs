use std::path::Path;

use anyhow::{Context, bail};
use serde_json::{Map, Value};
use tokio::fs;

pub async fn load_runtime_params(
    params_file: Option<&Path>,
    inline: &Value,
) -> anyhow::Result<Value> {
    let mut base = match params_file {
        Some(path) => parse_params_file(path).await?,
        None => Value::Object(Map::new()),
    };

    merge_values(&mut base, inline);
    Ok(base)
}

async fn parse_params_file(path: &Path) -> anyhow::Result<Value> {
    let contents = fs::read_to_string(path)
        .await
        .with_context(|| format!("failed to read params file: {}", path.display()))?;

    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    match extension.as_str() {
        "json" => serde_json::from_str(&contents)
            .with_context(|| format!("failed to parse JSON params: {}", path.display())),
        "yaml" | "yml" => serde_yaml::from_str(&contents)
            .with_context(|| format!("failed to parse YAML params: {}", path.display())),
        _ => bail!(
            "unsupported params file extension (use .json, .yaml, or .yml): {}",
            path.display()
        ),
    }
}

fn merge_values(base: &mut Value, overlay: &Value) {
    if overlay.is_null() {
        return;
    }

    let Value::Object(overlay_map) = overlay else {
        *base = overlay.clone();
        return;
    };

    if overlay_map.is_empty() {
        return;
    }

    let Value::Object(base_map) = base else {
        *base = overlay.clone();
        return;
    };

    for (key, value) in overlay_map {
        base_map.insert(key.clone(), value.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[tokio::test]
    async fn merges_inline_over_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("params.json");
        fs::write(&path, r#"{"chamber":"camara","plp_ids":["1"]}"#)
            .await
            .unwrap();

        let merged = load_runtime_params(
            Some(&path),
            &serde_json::json!({ "plp_ids": ["2"] }),
        )
        .await
        .unwrap();

        assert_eq!(merged["chamber"], "camara");
        assert_eq!(merged["plp_ids"], serde_json::json!(["2"]));
    }

    #[tokio::test]
    async fn inline_only_when_no_file() {
        let merged = load_runtime_params(None, &serde_json::json!({ "a": 1 }))
            .await
            .unwrap();
        assert_eq!(merged["a"], 1);
    }

    #[tokio::test]
    async fn rejects_unknown_extension() {
        let dir = tempfile::tempdir().unwrap();
        let path: PathBuf = dir.path().join("params.txt");
        fs::write(&path, "x").await.unwrap();
        let err = load_runtime_params(Some(&path), &serde_json::json!({}))
            .await
            .unwrap_err();
        assert!(err.to_string().contains("unsupported params file extension"));
    }
}
