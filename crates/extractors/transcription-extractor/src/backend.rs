use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use meada_core::TranscriptionExtractorConfig;
use reqwest::multipart;
use thiserror::Error;

use crate::client::Client;

#[derive(Debug, Error)]
pub enum TranscriptionError {
    #[error("transcription backend unavailable: {0}")]
    BackendUnavailable(String),
    #[error("transcription request failed: {message}")]
    RequestFailed { retryable: bool, message: String },
    #[error("transcription returned empty text")]
    EmptyResponse,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranscriptionResult {
    pub text: String,
    pub language: String,
    pub model: String,
    pub backend: &'static str,
}

#[async_trait]
pub trait TranscriptionBackend: Send + Sync {
    async fn transcribe(
        &self,
        bytes: &[u8],
        filename: &str,
        content_type: Option<&str>,
    ) -> Result<TranscriptionResult, TranscriptionError>;
}

pub struct MockBackend {
    text: String,
    language: String,
    model: String,
}

impl MockBackend {
    pub fn new(text: String, language: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            text,
            language: language.into(),
            model: model.into(),
        }
    }
}

#[async_trait]
impl TranscriptionBackend for MockBackend {
    async fn transcribe(
        &self,
        _bytes: &[u8],
        _filename: &str,
        _content_type: Option<&str>,
    ) -> Result<TranscriptionResult, TranscriptionError> {
        Ok(TranscriptionResult {
            text: self.text.clone(),
            language: self.language.clone(),
            model: self.model.clone(),
            backend: "mock",
        })
    }
}

pub struct SpeachesBackend {
    client: Client,
    config: TranscriptionExtractorConfig,
}

impl SpeachesBackend {
    pub fn new(config: TranscriptionExtractorConfig) -> Result<Self, TranscriptionError> {
        let timeout = Duration::from_secs(config.timeout_secs);
        let client = Client::new_with_client(
            &config.base_url,
            reqwest::Client::builder()
                .timeout(timeout)
                .build()
                .map_err(|err| TranscriptionError::BackendUnavailable(err.to_string()))?,
        )
        .with_bearer_token(&config.api_key);

        Ok(Self { client, config })
    }
}

#[async_trait]
impl TranscriptionBackend for SpeachesBackend {
    async fn transcribe(
        &self,
        bytes: &[u8],
        filename: &str,
        content_type: Option<&str>,
    ) -> Result<TranscriptionResult, TranscriptionError> {
        let mut part = multipart::Part::bytes(bytes.to_vec()).file_name(filename.to_string());
        if let Some(content_type) = content_type {
            part = part
                .mime_str(content_type)
                .map_err(|err| TranscriptionError::RequestFailed {
                    retryable: false,
                    message: err.to_string(),
                })?;
        }

        let response = self
            .client
            .create_transcription()
            .send(
                part,
                &self.config.model,
                Some(self.config.language.as_str()),
                Some(self.config.response_format.as_str()),
            )
            .await
            .map_err(map_reqwest_error)?;

        let text = response.text.trim().to_string();
        if text.is_empty() {
            return Err(TranscriptionError::EmptyResponse);
        }

        Ok(TranscriptionResult {
            text,
            language: self.config.language.clone(),
            model: self.config.model.clone(),
            backend: "speaches",
        })
    }
}

pub fn create_backend(
    config: &TranscriptionExtractorConfig,
) -> Result<Arc<dyn TranscriptionBackend>, TranscriptionError> {
    if let Some(text) = &config.mock_text {
        return Ok(Arc::new(MockBackend::new(
            text.clone(),
            config.language.clone(),
            config.model.clone(),
        )));
    }

    Ok(Arc::new(SpeachesBackend::new(config.clone())?))
}

fn map_reqwest_error(err: reqwest::Error) -> TranscriptionError {
    if err.is_timeout() || err.is_connect() || err.is_request() {
        return TranscriptionError::RequestFailed {
            retryable: true,
            message: err.to_string(),
        };
    }

    if let Some(status) = err.status() {
        let retryable = status.is_server_error() || status.as_u16() == 429;
        return TranscriptionError::RequestFailed {
            retryable,
            message: format!("HTTP {status}: {err}"),
        };
    }

    TranscriptionError::RequestFailed {
        retryable: false,
        message: err.to_string(),
    }
}
