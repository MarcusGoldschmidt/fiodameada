use async_trait::async_trait;
use meada_core::{ChatMessageRole, GenerationConfig};
use serde::Deserialize;

use super::{GenerationProvider, RagAnswer};

pub struct OllamaGenerationProvider {
    config: GenerationConfig,
    client: reqwest::Client,
}

impl OllamaGenerationProvider {
    pub fn new(config: GenerationConfig) -> Self {
        Self {
            config,
            client: reqwest::Client::new(),
        }
    }

    fn build_prompt(
        query: &str,
        history: &[(ChatMessageRole, String)],
        context_blocks: &[(String, String)],
    ) -> String {
        let mut prompt = String::from(
            "You are a retrieval-augmented assistant. Answer using only the provided chunks. \
             Respond in JSON with keys: answer, citations (array of {chunk_id, quote, confidence}), justification.\n\n",
        );
        for (chunk_id, text) in context_blocks {
            prompt.push_str(&format!("[chunk:{chunk_id}]\n{text}\n\n"));
        }
        if !history.is_empty() {
            prompt.push_str("Conversation history:\n");
            for (role, content) in history {
                let label = match role {
                    ChatMessageRole::User => "User",
                    ChatMessageRole::Assistant => "Assistant",
                };
                prompt.push_str(&format!("{label}: {content}\n"));
            }
            prompt.push('\n');
        }
        prompt.push_str(&format!("Question: {query}\nJSON:"));
        prompt
    }
}

#[derive(Debug, Deserialize)]
struct OllamaGenerateResponse {
    response: String,
}

#[async_trait]
impl GenerationProvider for OllamaGenerationProvider {
    fn model_name(&self) -> &str {
        &self.config.model
    }

    async fn ask(
        &self,
        query: &str,
        context_blocks: &[(String, String)],
    ) -> anyhow::Result<RagAnswer> {
        self.ask_with_history(query, &[], context_blocks).await
    }

    async fn ask_with_history(
        &self,
        query: &str,
        history: &[(ChatMessageRole, String)],
        context_blocks: &[(String, String)],
    ) -> anyhow::Result<RagAnswer> {
        let url = format!("{}/api/generate", self.config.base_url.trim_end_matches('/'));
        let response = self
            .client
            .post(url)
            .json(&serde_json::json!({
                "model": self.config.model,
                "prompt": Self::build_prompt(query, history, context_blocks),
                "stream": false,
                "format": "json",
                "options": {
                    "temperature": self.config.temperature,
                }
            }))
            .send()
            .await?
            .error_for_status()?;
        let body: OllamaGenerateResponse = response.json().await?;
        let parsed: RagAnswer = serde_json::from_str(&body.response).unwrap_or(RagAnswer {
            answer: body.response,
            citations: Vec::new(),
            justification: "Ollama returned unstructured output".to_string(),
        });
        Ok(parsed)
    }
}
