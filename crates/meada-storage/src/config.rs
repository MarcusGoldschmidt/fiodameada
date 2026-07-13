use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum StorageConfig {
    Memory,
    Filesystem { root: PathBuf },
    FilesystemTemp,
}
