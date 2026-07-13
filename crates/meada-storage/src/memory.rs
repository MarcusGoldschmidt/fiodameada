use crate::service::StorageService;
use anyhow::anyhow;
use std::collections::HashMap;
use tokio::io::AsyncReadExt;
use tokio::sync::RwLock;

#[derive(Debug, Default)]
pub struct MemoryStorage {
    inner: RwLock<HashMap<String, Vec<u8>>>,
}

impl MemoryStorage {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl StorageService for MemoryStorage {
    async fn store_reader(
        &self,
        key: &str,
        reader: &mut (dyn tokio::io::AsyncRead + Send + Unpin),
    ) -> anyhow::Result<()> {
        let mut data = Vec::new();
        reader.read_to_end(&mut data).await?;
        self.inner.write().await.insert(key.to_string(), data);
        Ok(())
    }

    async fn get(&self, key: &str) -> anyhow::Result<Vec<u8>> {
        self.inner
            .read()
            .await
            .get(key)
            .cloned()
            .ok_or_else(|| anyhow!("storage key {key} not found"))
    }

    async fn get_reader(
        &self,
        key: &str,
    ) -> anyhow::Result<Box<dyn tokio::io::AsyncRead + Send + Unpin>> {
        let data = self.get(key).await?;
        Ok(Box::new(std::io::Cursor::new(data)))
    }

    async fn delete(&self, key: &str) -> anyhow::Result<()> {
        self.inner.write().await.remove(key);
        Ok(())
    }

    async fn list(&self, prefix: &str) -> anyhow::Result<Vec<String>> {
        let keys = self
            .inner
            .read()
            .await
            .keys()
            .filter(|key| key.starts_with(prefix))
            .cloned()
            .collect();

        Ok(keys)
    }

    async fn exists(&self, key: &str) -> anyhow::Result<bool> {
        Ok(self.inner.read().await.contains_key(key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn memory_storage_round_trip() {
        let storage = MemoryStorage::new();

        storage.store("jobs/1", b"hello").await.unwrap();
        assert!(storage.exists("jobs/1").await.unwrap());
        assert_eq!(storage.get("jobs/1").await.unwrap(), b"hello");
        assert_eq!(
            storage.list("jobs/").await.unwrap(),
            vec!["jobs/1".to_string()]
        );

        storage.delete("jobs/1").await.unwrap();
        assert!(!storage.exists("jobs/1").await.unwrap());
    }

    #[tokio::test]
    async fn memory_storage_store_reader_round_trip() {
        let storage = MemoryStorage::new();
        let mut reader = std::io::Cursor::new(b"streamed");

        storage
            .store_reader("jobs/reader", &mut reader)
            .await
            .unwrap();
        assert_eq!(storage.get("jobs/reader").await.unwrap(), b"streamed");
    }

    #[tokio::test]
    async fn memory_storage_get_reader_round_trip() {
        let storage = MemoryStorage::new();
        let mut reader = std::io::Cursor::new(b"streamed");

        storage
            .store_reader("jobs/reader", &mut reader)
            .await
            .unwrap();

        let mut reader = storage.get_reader("jobs/reader").await.unwrap();
        let mut data = Vec::new();
        reader.read_to_end(&mut data).await.unwrap();
        assert_eq!(data, b"streamed");
    }
}
