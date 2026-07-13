mod backend;
mod client;
mod extract;

use std::sync::Arc;

use meada_core::TranscriptionExtractorConfig;
use meada_extractor::{
    EvidenceInput, Extractor, ExtractorError, ExtractorSession, FatalReason, Pagination,
    PaginationKind, RetryableReason, SkipReason, read_bytes, resolve_content_source,
};
use meada_storage::StorageService;

pub use backend::{
    MockBackend, TranscriptionBackend, TranscriptionError, TranscriptionResult, create_backend,
};
pub use extract::{emit_transcription_derivative, is_transcribable_media, media_filename};

pub struct TranscriptionExtractor {
    storage: Arc<dyn StorageService>,
    config: TranscriptionExtractorConfig,
    backend: Option<Arc<dyn TranscriptionBackend>>,
}

impl TranscriptionExtractor {
    pub fn new(storage: Arc<dyn StorageService>, config: TranscriptionExtractorConfig) -> Self {
        let backend = create_backend(&config).ok();
        Self {
            storage,
            config,
            backend,
        }
    }

    pub fn with_backend(
        storage: Arc<dyn StorageService>,
        config: TranscriptionExtractorConfig,
        backend: Arc<dyn TranscriptionBackend>,
    ) -> Self {
        Self {
            storage,
            config,
            backend: Some(backend),
        }
    }
}

#[async_trait::async_trait]
impl Extractor for TranscriptionExtractor {
    fn kind(&self) -> &'static str {
        "transcription"
    }

    async fn extract(
        &self,
        session: &mut dyn ExtractorSession,
        evidence: EvidenceInput,
        pagination: Pagination,
    ) -> Result<(), ExtractorError> {
        if pagination.kind != PaginationKind::None {
            return Err(ExtractorError::Fatal(FatalReason::UnsupportedPagination {
                kind: format!("expected none, got {:?}", pagination.kind),
            }));
        }

        if !self.config.enabled {
            return Err(ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "transcription extractor disabled".to_string(),
            }));
        }

        if !is_transcribable_media(&evidence) {
            return Err(ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "not audio or video".to_string(),
            }));
        }

        let backend = self.backend.as_ref().ok_or_else(|| {
            ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "no transcription backend available".to_string(),
            })
        })?;

        let source = resolve_content_source(&evidence).ok_or_else(|| {
            ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "no content source".to_string(),
            })
        })?;

        let bytes = read_bytes(source, self.storage.as_ref())
            .await
            .map_err(|err| {
                ExtractorError::Retryable(RetryableReason::TempIo {
                    message: err.to_string(),
                })
            })?;

        if bytes.len() as u64 > self.config.max_media_bytes {
            return Err(ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: format!(
                    "media exceeds max_media_bytes ({})",
                    self.config.max_media_bytes
                ),
            }));
        }

        let mime = evidence
            .mime_type
            .as_deref()
            .or(evidence.storage_content_type.as_deref());
        let filename = media_filename(&evidence.source_key, mime);
        let backend = Arc::clone(backend);
        let result = backend
            .transcribe(&bytes, &filename, mime)
            .await
            .map_err(map_transcription_error)?;

        if !emit_transcription_derivative(session, &result, &self.config).await? {
            return Err(ExtractorError::Skipped(SkipReason::EmptyContent));
        }

        Ok(())
    }
}

fn map_transcription_error(err: TranscriptionError) -> ExtractorError {
    match err {
        TranscriptionError::BackendUnavailable(reason) => {
            ExtractorError::Skipped(SkipReason::NotApplicable { reason })
        }
        TranscriptionError::RequestFailed { retryable, message } => {
            if retryable {
                ExtractorError::Retryable(RetryableReason::TempIo { message })
            } else {
                ExtractorError::Skipped(SkipReason::NotApplicable { reason: message })
            }
        }
        TranscriptionError::EmptyResponse => ExtractorError::Skipped(SkipReason::EmptyContent),
    }
}
