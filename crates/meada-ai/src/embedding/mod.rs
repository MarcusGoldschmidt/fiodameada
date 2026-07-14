use async_trait::async_trait;
use meada_core::EmbeddingConfig;

#[async_trait]
pub trait EmbeddingProvider: Send + Sync {
    fn model_name(&self) -> &str;
    fn dimensions(&self) -> usize;
    async fn embed(&self, texts: &[String]) -> anyhow::Result<Vec<Vec<f32>>>;
    async fn embed_one(&self, text: &str) -> anyhow::Result<Vec<f32>> {
        let mut out = self.embed(&[text.to_string()]).await?;
        out.pop()
            .ok_or_else(|| anyhow::anyhow!("embedding provider returned empty batch"))
    }
}

pub mod mock;
pub mod ollama;

#[cfg(test)]
mod tests;

pub use mock::MockEmbeddingProvider;
pub use ollama::OllamaEmbeddingProvider;

pub fn resolve_embedding_provider(config: &EmbeddingConfig) -> Box<dyn EmbeddingProvider> {
    match config.provider.as_str() {
        "ollama" => Box::new(OllamaEmbeddingProvider::new(config.clone())),
        _ => Box::new(MockEmbeddingProvider::new(config.clone())),
    }
}
