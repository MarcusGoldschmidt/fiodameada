mod config;
mod filesystem;
mod memory;
mod service;

use std::sync::Arc;

pub use config::StorageConfig;
pub use filesystem::FilesystemStorage;
pub use memory::MemoryStorage;
pub use service::StorageService;

pub fn build(config: StorageConfig) -> anyhow::Result<Arc<dyn StorageService>> {
    let storage: Arc<dyn StorageService> = match config {
        StorageConfig::Memory => Arc::new(MemoryStorage::new()),
        StorageConfig::Filesystem { root } => Arc::new(FilesystemStorage::new(root)),
        StorageConfig::FilesystemTemp => Arc::new(FilesystemStorage::new_temp()?),
    };

    Ok(storage)
}
