#[cfg(test)]
mod tests {
    use meada_core::EmbeddingConfig;
    use wiremock::matchers::{body_json, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use crate::embedding::{EmbeddingProvider, OllamaEmbeddingProvider};

    #[tokio::test]
    async fn embed_calls_api_embed_with_input_field() {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/api/embed"))
            .and(body_json(serde_json::json!({
                "model": "nomic-embed-text",
                "input": ["chunk one", "chunk two"]
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "model": "nomic-embed-text",
                "embeddings": [
                    [0.1, 0.2, 0.3],
                    [0.4, 0.5, 0.6]
                ]
            })))
            .mount(&server)
            .await;

        let provider = OllamaEmbeddingProvider::new(EmbeddingConfig {
            provider: "ollama".to_string(),
            base_url: server.uri(),
            model: "nomic-embed-text".to_string(),
            dimensions: 3,
        });

        let texts = vec!["chunk one".to_string(), "chunk two".to_string()];
        let out = provider.embed(&texts).await.unwrap();

        assert_eq!(out.len(), 2);
        assert_eq!(out[0], vec![0.1, 0.2, 0.3]);
        assert_eq!(out[1], vec![0.4, 0.5, 0.6]);
    }

    #[tokio::test]
    async fn embed_one_uses_single_input_batch() {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/api/embed"))
            .and(body_json(serde_json::json!({
                "model": "nomic-embed-text",
                "input": ["solo chunk"]
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "embeddings": [[1.0, 0.0, 0.0]]
            })))
            .mount(&server)
            .await;

        let provider = OllamaEmbeddingProvider::new(EmbeddingConfig {
            provider: "ollama".to_string(),
            base_url: server.uri(),
            model: "nomic-embed-text".to_string(),
            dimensions: 3,
        });

        let out = provider.embed_one("solo chunk").await.unwrap();
        assert_eq!(out, vec![1.0, 0.0, 0.0]);
    }
}
