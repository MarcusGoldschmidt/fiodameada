use async_trait::async_trait;
use meada_core::EmbeddingConfig;
use serde::Deserialize;

use super::EmbeddingProvider;

pub struct OllamaEmbeddingProvider {
    config: EmbeddingConfig,
    client: reqwest::Client,
}

impl OllamaEmbeddingProvider {
    pub fn new(config: EmbeddingConfig) -> Self {
        Self {
            config,
            client: reqwest::Client::new(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct OllamaEmbedResponse {
    embeddings: Vec<Vec<f32>>,
}

#[async_trait]
impl EmbeddingProvider for OllamaEmbeddingProvider {
    fn model_name(&self) -> &str {
        &self.config.model
    }

    fn dimensions(&self) -> usize {
        self.config.dimensions as usize
    }

    async fn embed(&self, texts: &[String]) -> anyhow::Result<Vec<Vec<f32>>> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }

        let url = format!("{}/api/embed", self.config.base_url.trim_end_matches('/'));
        let response = self
            .client
            .post(url)
            .json(&serde_json::json!({
                "model": self.config.model,
                "input": texts,
            }))
            .send()
            .await?
            .error_for_status()?;
        let body: OllamaEmbedResponse = response.json().await?;
        if body.embeddings.len() != texts.len() {
            anyhow::bail!(
                "ollama returned {} embeddings for {} inputs",
                body.embeddings.len(),
                texts.len()
            );
        }
        Ok(body.embeddings)
    }
}
