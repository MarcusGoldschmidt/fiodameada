//! HTTP client for `openapi/audio-transcription.yaml`.
//!
//! Progenitor does not yet support `multipart/form-data` request bodies in
//! released builds, so this module implements the documented OpenAI-compatible
//! transcription endpoint with `reqwest`.

use reqwest::multipart::{Form, Part};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct CreateTranscriptionResponseJson {
    pub text: String,
}

#[derive(Debug)]
pub struct Client {
    http: reqwest::Client,
    base_url: String,
    token: Option<String>,
}

impl Client {
    #[allow(dead_code)]
    pub fn new(base_url: &str) -> Self {
        Self::new_with_client(base_url, reqwest::Client::new())
    }

    pub fn new_with_client(base_url: &str, http: reqwest::Client) -> Self {
        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_string(),
            token: None,
        }
    }

    pub fn with_bearer_token(mut self, token: &str) -> Self {
        self.token = Some(token.to_string());
        self
    }

    pub fn create_transcription(&self) -> CreateTranscriptionBuilder<'_> {
        CreateTranscriptionBuilder { client: self }
    }
}

pub struct CreateTranscriptionBuilder<'a> {
    client: &'a Client,
}

impl<'a> CreateTranscriptionBuilder<'a> {
    pub async fn send(
        self,
        file: Part,
        model: &str,
        language: Option<&str>,
        response_format: Option<&str>,
    ) -> Result<CreateTranscriptionResponseJson, reqwest::Error> {
        let mut form = Form::new().part("file", file).text("model", model.to_string());

        if let Some(language) = language.filter(|value| !value.is_empty()) {
            form = form.text("language", language.to_string());
        }
        if let Some(response_format) = response_format.filter(|value| !value.is_empty()) {
            form = form.text("response_format", response_format.to_string());
        }

        let mut request = self
            .client
            .http
            .post(format!("{}/audio/transcriptions", self.client.base_url))
            .multipart(form);

        if let Some(token) = &self.client.token {
            request = request.bearer_auth(token);
        }

        request.send().await?.error_for_status()?.json().await
    }
}
