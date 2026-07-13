use std::sync::Arc;

use image::DynamicImage;
use meada_core::OcrExtractorConfig;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum OcrError {
    #[error("ocr backend unavailable: {0}")]
    BackendUnavailable(String),
    #[error("ocr failed: {0}")]
    RecognitionFailed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcrResult {
    pub text: String,
    pub language: String,
    pub backend: &'static str,
}

pub trait OcrBackend: Send + Sync {
    fn recognize(&self, image: &DynamicImage) -> Result<OcrResult, OcrError>;
}

pub struct MockBackend {
    text: String,
    language: String,
}

impl MockBackend {
    pub fn new(text: String, language: impl Into<String>) -> Self {
        Self {
            text,
            language: language.into(),
        }
    }
}

impl OcrBackend for MockBackend {
    fn recognize(&self, _image: &DynamicImage) -> Result<OcrResult, OcrError> {
        Ok(OcrResult {
            text: self.text.clone(),
            language: self.language.clone(),
            backend: "mock",
        })
    }
}

pub fn create_backend(config: &OcrExtractorConfig) -> Result<Arc<dyn OcrBackend>, OcrError> {
    if let Some(text) = &config.mock_text {
        return Ok(Arc::new(MockBackend::new(
            text.clone(),
            config.languages.clone(),
        )));
    }

    #[cfg(feature = "tesseract")]
    {
        return Ok(Arc::new(crate::tesseract::TesseractBackend::new(config)?));
    }

    #[cfg(not(feature = "tesseract"))]
    {
        Err(OcrError::BackendUnavailable(
            "tesseract feature not enabled".to_string(),
        ))
    }
}
