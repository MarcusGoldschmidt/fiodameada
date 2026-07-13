use crate::service::StorageService;
use anyhow::Context;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct FilesystemStorage {
    inner: Arc<FilesystemStorageInner>,
}

#[derive(Debug)]
struct FilesystemStorageInner {
    root: PathBuf,
    owned: bool,
}

impl FilesystemStorage {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            inner: Arc::new(FilesystemStorageInner {
                root: root.into(),
                owned: false,
            }),
        }
    }

    pub fn new_temp() -> anyhow::Result<Self> {
        let root = std::env::temp_dir().join(format!("meada-storage-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).with_context(|| {
            format!("failed to create temp storage directory {}", root.display())
        })?;

        Ok(Self {
            inner: Arc::new(FilesystemStorageInner { root, owned: true }),
        })
    }

    fn resolve_path(&self, key: &str) -> PathBuf {
        self.inner.root.join(key)
    }

    fn list_files(dir: &Path, prefix: &Path, output: &mut Vec<String>) -> anyhow::Result<()> {
        for entry in std::fs::read_dir(dir)
            .with_context(|| format!("failed to read directory {}", dir.display()))?
        {
            let entry = entry?;
            let path = entry.path();

            if path.is_dir() {
                Self::list_files(&path, prefix, output)?;
            } else if let Ok(relative) = path.strip_prefix(prefix) {
                output.push(relative.to_string_lossy().to_string());
            }
        }

        Ok(())
    }
}

impl Drop for FilesystemStorageInner {
    fn drop(&mut self) {
        if self.owned {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }
}

#[async_trait::async_trait]
impl StorageService for FilesystemStorage {
    async fn store_reader(
        &self,
        key: &str,
        reader: &mut (dyn tokio::io::AsyncRead + Send + Unpin),
    ) -> anyhow::Result<()> {
        let path = self.resolve_path(key);

        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await.with_context(|| {
                format!("failed to create storage directory {}", parent.display())
            })?;
        }

        let mut file = tokio::fs::File::create(&path).await.with_context(|| {
            format!("failed to create storage key {key} at {}", path.display())
        })?;
        tokio::io::copy(reader, &mut file)
            .await
            .with_context(|| format!("failed to write storage key {key} to {}", path.display()))?;

        Ok(())
    }

    async fn get(&self, key: &str) -> anyhow::Result<Vec<u8>> {
        let path = self.resolve_path(key);
        std::fs::read(&path)
            .with_context(|| format!("failed to read storage key {key} from {}", path.display()))
    }

    async fn get_reader(
        &self,
        key: &str,
    ) -> anyhow::Result<Box<dyn tokio::io::AsyncRead + Send + Unpin>> {
        let path = self.resolve_path(key);
        let file = tokio::fs::File::open(&path).await.with_context(|| {
            format!("failed to open storage key {key} at {}", path.display())
        })?;
        Ok(Box::new(file))
    }

    async fn delete(&self, key: &str) -> anyhow::Result<()> {
        let path = self.resolve_path(key);

        if path.exists() {
            std::fs::remove_file(&path).with_context(|| {
                format!("failed to delete storage key {key} from {}", path.display())
            })?;
        }

        Ok(())
    }

    async fn list(&self, prefix: &str) -> anyhow::Result<Vec<String>> {
        let mut output = Vec::new();
        let root = self.inner.root.as_path();

        if root.exists() {
            Self::list_files(root, root, &mut output)?;
        }

        Ok(output
            .into_iter()
            .filter(|key| key.starts_with(prefix))
            .collect())
    }

    async fn exists(&self, key: &str) -> anyhow::Result<bool> {
        Ok(self.resolve_path(key).exists())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[tokio::test]
    async fn filesystem_storage_round_trip() {
        let root = std::env::temp_dir().join(format!("meada-storage-{}", Uuid::new_v4()));
        let storage = FilesystemStorage::new(&root);

        storage.store("jobs/2", b"world").await.unwrap();
        assert!(storage.exists("jobs/2").await.unwrap());
        assert_eq!(storage.get("jobs/2").await.unwrap(), b"world");
        assert_eq!(
            storage.list("jobs/").await.unwrap(),
            vec!["jobs/2".to_string()]
        );

        storage.delete("jobs/2").await.unwrap();
        assert!(!storage.exists("jobs/2").await.unwrap());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn filesystem_storage_store_reader_round_trip() {
        let root = std::env::temp_dir().join(format!("meada-storage-{}", Uuid::new_v4()));
        let storage = FilesystemStorage::new(&root);
        let mut reader = std::io::Cursor::new(b"streamed payload");

        storage
            .store_reader("jobs/reader", &mut reader)
            .await
            .unwrap();
        assert!(storage.exists("jobs/reader").await.unwrap());
        assert_eq!(
            storage.get("jobs/reader").await.unwrap(),
            b"streamed payload"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn filesystem_storage_get_reader_round_trip() {
        use tokio::io::AsyncReadExt;

        let root = std::env::temp_dir().join(format!("meada-storage-{}", Uuid::new_v4()));
        let storage = FilesystemStorage::new(&root);
        let mut reader = std::io::Cursor::new(b"streamed payload");

        storage
            .store_reader("jobs/reader", &mut reader)
            .await
            .unwrap();

        let mut reader = storage.get_reader("jobs/reader").await.unwrap();
        let mut data = Vec::new();
        reader.read_to_end(&mut data).await.unwrap();
        assert_eq!(data, b"streamed payload");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn temp_filesystem_storage_cleans_up_on_drop() {
        let root = {
            let storage = FilesystemStorage::new_temp().unwrap();
            let root = storage.inner.root.clone();

            storage.store("jobs/3", b"temp").await.unwrap();
            assert!(root.exists());

            root
        };

        assert!(!root.exists());
    }
}
