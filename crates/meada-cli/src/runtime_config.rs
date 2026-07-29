use std::path::{Path, PathBuf};

use anyhow::Context;
use meada::DbConfig;
use meada_db::db_config_from_database;
use meada_core::DatabaseConfig;
use serde::Deserialize;
use tokio::fs;

use crate::config::{blobs_path, db_path};

#[derive(Debug, Clone)]
pub struct RuntimeConfig {
    pub data_dir: PathBuf,
    pub db: DbConfig,
}

#[derive(Debug, Default, Deserialize)]
struct PartialConfig {
    #[serde(default)]
    database: Option<DatabaseConfig>,
}

pub async fn resolve_runtime_config(
    cli_data_dir: PathBuf,
    config_path: Option<&Path>,
) -> anyhow::Result<RuntimeConfig> {
    let (data_dir, db): (PathBuf, DbConfig) = if let Some(path) = config_path {
        let database = parse_database_section(path).await?;
        if let Some(mut database) = database {
            database.validate()?;
            database.resolve_paths(path)?;
            let data_dir = database.effective_data_dir(&cli_data_dir);
            let db = db_config_from_database(&database, &data_dir);
            (data_dir, db)
        } else {
            (
                cli_data_dir.clone(),
                DbConfig::filesystem(db_path(&cli_data_dir)),
            )
        }
    } else {
        (
            cli_data_dir.clone(),
            DbConfig::filesystem(db_path(&cli_data_dir)),
        )
    };

    ensure_storage_dirs(&data_dir, db.is_local()).await?;

    Ok(RuntimeConfig { data_dir, db })
}

async fn parse_database_section(config_path: &Path) -> anyhow::Result<Option<DatabaseConfig>> {
    let contents = fs::read_to_string(config_path)
        .await
        .with_context(|| format!("failed to read config file: {}", config_path.display()))?;

    let partial: PartialConfig = serde_yaml::from_str(&contents)
        .with_context(|| format!("failed to parse YAML config: {}", config_path.display()))?;

    Ok(partial.database)
}

async fn ensure_storage_dirs(data_dir: &Path, db_is_local: bool) -> anyhow::Result<()> {
    if db_is_local {
        let db = db_path(data_dir);
        fs::create_dir_all(&db)
            .await
            .with_context(|| format!("failed to create {}", db.display()))?;
    }

    let blobs = blobs_path(data_dir);
    fs::create_dir_all(&blobs)
        .await
        .with_context(|| format!("failed to create {}", blobs.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn yaml_data_dir_overrides_cli() {
        let dir = tempfile::tempdir().unwrap();
        let yaml_data = dir.path().join("yaml-data");
        fs::create_dir_all(&yaml_data).await.unwrap();

        let config_path = dir.path().join("case.yaml");
        let yaml = format!(
            r#"
database:
  kind: local
  data_dir: {}
case:
  name: test
sources:
  - name: main
    kind: folder
    path: {}
"#,
            yaml_data.display(),
            yaml_data.display()
        );
        fs::write(&config_path, yaml).await.unwrap();

        let runtime = resolve_runtime_config(
            PathBuf::from("/cli/fallback"),
            Some(&config_path),
        )
        .await
        .unwrap();

        assert_eq!(
            runtime.data_dir,
            yaml_data.canonicalize().unwrap()
        );
        assert!(runtime.db.is_local());
    }

    #[tokio::test]
    async fn omitted_database_section_uses_cli_data_dir() {
        let dir = tempfile::tempdir().unwrap();
        let cli_data = dir.path().join("cli-data");
        let config_path = dir.path().join("case.yaml");
        fs::write(
            &config_path,
            r#"
case:
  name: test
sources:
  - name: main
    kind: folder
    path: /tmp
"#,
        )
        .await
        .unwrap();

        let runtime = resolve_runtime_config(cli_data.clone(), Some(&config_path))
            .await
            .unwrap();

        assert_eq!(runtime.data_dir, cli_data);
    }

    #[tokio::test]
    async fn no_config_path_uses_cli_data_dir() {
        let dir = tempfile::tempdir().unwrap();
        let cli_data = dir.path().join("cli-data");

        let runtime = resolve_runtime_config(cli_data.clone(), None)
            .await
            .unwrap();

        assert_eq!(runtime.data_dir, cli_data);
        assert!(runtime.db.is_local());
    }
}
