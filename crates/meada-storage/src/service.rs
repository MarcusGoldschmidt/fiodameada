#[async_trait::async_trait]
pub trait StorageService: Send + Sync {
    async fn store_reader(
        &self,
        key: &str,
        reader: &mut (dyn tokio::io::AsyncRead + Send + Unpin),
    ) -> anyhow::Result<()>;

    async fn store(&self, key: &str, data: &[u8]) -> anyhow::Result<()> {
        let mut cursor = std::io::Cursor::new(data);
        self.store_reader(key, &mut cursor).await
    }

    async fn get(&self, key: &str) -> anyhow::Result<Vec<u8>>;

    async fn get_reader(
        &self,
        key: &str,
    ) -> anyhow::Result<Box<dyn tokio::io::AsyncRead + Send + Unpin>>;

    async fn delete(&self, key: &str) -> anyhow::Result<()>;

    async fn list(&self, prefix: &str) -> anyhow::Result<Vec<String>>;

    async fn exists(&self, key: &str) -> anyhow::Result<bool>;
}
