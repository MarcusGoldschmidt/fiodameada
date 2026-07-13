mod backend;
mod extract;

#[cfg(feature = "tesseract")]
mod tesseract;

use std::sync::Arc;

use meada_core::OcrExtractorConfig;
use meada_extractor::{
    EvidenceInput, Extractor, ExtractorError, ExtractorSession, FatalReason, Pagination,
    PaginationKind, RetryableReason, SkipReason, read_bytes, resolve_content_source,
};
use meada_storage::StorageService;

pub use backend::{MockBackend, OcrBackend, OcrError, OcrResult, create_backend};
pub use extract::{decode_image, emit_ocr_derivative, recognize_image};

pub struct OcrExtractor {
    storage: Arc<dyn StorageService>,
    config: OcrExtractorConfig,
    backend: Option<Arc<dyn OcrBackend>>,
}

impl OcrExtractor {
    pub fn new(storage: Arc<dyn StorageService>, config: OcrExtractorConfig) -> Self {
        let backend = create_backend(&config).ok();
        Self {
            storage,
            config,
            backend,
        }
    }

    pub fn with_backend(
        storage: Arc<dyn StorageService>,
        config: OcrExtractorConfig,
        backend: Arc<dyn OcrBackend>,
    ) -> Self {
        Self {
            storage,
            config,
            backend: Some(backend),
        }
    }
}

fn is_image(evidence: &EvidenceInput) -> bool {
    evidence
        .mime_type
        .as_deref()
        .or(evidence.storage_content_type.as_deref())
        .is_some_and(|mime| mime.starts_with("image/"))
}

#[async_trait::async_trait]
impl Extractor for OcrExtractor {
    fn kind(&self) -> &'static str {
        "ocr"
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
                reason: "ocr extractor disabled".to_string(),
            }));
        }

        if !is_image(&evidence) {
            return Err(ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "not an image".to_string(),
            }));
        }

        let backend = self.backend.as_ref().ok_or_else(|| {
            ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "no OCR backend available".to_string(),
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

        if bytes.len() as u64 > self.config.max_image_bytes {
            return Err(ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: format!(
                    "image exceeds max_image_bytes ({})",
                    self.config.max_image_bytes
                ),
            }));
        }

        let backend = Arc::clone(backend);
        let result = tokio::task::spawn_blocking(move || {
            let image = decode_image(&bytes)?;
            recognize_image(backend.as_ref(), &image)
        })
        .await
        .map_err(|err| ExtractorError::Fatal(FatalReason::ParseError {
            message: format!("ocr task failed: {err}"),
        }))??;

        if !emit_ocr_derivative(session, &result, &self.config).await? {
            return Err(ExtractorError::Skipped(SkipReason::EmptyContent));
        }

        Ok(())
    }
}
