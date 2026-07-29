use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use meada::{DB, DbConfig};
use tokio::fs;

pub const DEFAULT_DATA_DIR: &str = "fiodameada-db";

pub fn db_path(data_dir: &Path) -> PathBuf {
    data_dir.join("db")
}

pub async fn connect_db_config(config: &DbConfig) -> anyhow::Result<DB> {
    meada::db::connect(&config.clone().quiet_sync())
        .await
        .context("failed to connect to database")
}

pub async fn connect_db(data_dir: &Path) -> anyhow::Result<DB> {
    validate_data_dir(data_dir).await?;
    connect_db_config(&DbConfig::filesystem(db_path(data_dir))).await
}

pub async fn validate_data_dir(data_dir: &Path) -> anyhow::Result<()> {
    let path = db_path(data_dir);
    let metadata = fs::metadata(&path)
        .await
        .with_context(|| format!("data directory not found: {}", data_dir.display()))?;

    if !metadata.is_dir() {
        bail!(
            "expected database directory at {} — run `meada run --folder <path>` first",
            path.display()
        );
    }

    Ok(())
}
