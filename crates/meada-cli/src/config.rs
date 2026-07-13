use std::path::{Path, PathBuf};

pub use meada_api::db::DEFAULT_DATA_DIR;

pub const DEFAULT_CASE: &str = "DEFAULT_CASE";

pub fn db_path(data_dir: &Path) -> PathBuf {
    data_dir.join("db")
}

pub fn blobs_path(data_dir: &Path) -> PathBuf {
    data_dir.join("blobs")
}
