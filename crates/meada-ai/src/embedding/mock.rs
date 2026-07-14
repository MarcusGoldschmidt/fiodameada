use async_trait::async_trait;
use meada_core::EmbeddingConfig;

use super::EmbeddingProvider;

pub struct MockEmbeddingProvider {
    config: EmbeddingConfig,
}

impl MockEmbeddingProvider {
    pub fn new(config: EmbeddingConfig) -> Self {
        Self { config }
    }

    fn pseudo_vector(text: &str, dimensions: usize) -> Vec<f32> {
        let mut out = vec![0.0f32; dimensions];
        for (idx, byte) in text.as_bytes().iter().enumerate() {
            out[idx % dimensions] += (*byte as f32) / 255.0;
        }
        let norm = out.iter().map(|v| v * v).sum::<f32>().sqrt();
        if norm > 0.0 {
            for value in &mut out {
                *value /= norm;
            }
        }
        out
    }
}

#[async_trait]
impl EmbeddingProvider for MockEmbeddingProvider {
    fn model_name(&self) -> &str {
        &self.config.model
    }

    fn dimensions(&self) -> usize {
        self.config.dimensions as usize
    }

    async fn embed(&self, texts: &[String]) -> anyhow::Result<Vec<Vec<f32>>> {
        Ok(texts
            .iter()
            .map(|text| Self::pseudo_vector(text, self.dimensions()))
            .collect())
    }
}
