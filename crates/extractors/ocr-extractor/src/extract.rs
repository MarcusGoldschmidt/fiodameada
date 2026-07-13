use bytes::Bytes;
use image::DynamicImage;
use meada_core::{OcrExtractorConfig, primary_handler};
use meada_extractor::{DerivedEvidenceSpec, ExtractorError, ExtractorSession, SkipReason};
use serde_json::json;

use crate::backend::{OcrBackend, OcrError, OcrResult};

pub fn decode_image(bytes: &[u8]) -> Result<DynamicImage, ExtractorError> {
    image::load_from_memory(bytes).map_err(|err| {
        ExtractorError::Skipped(SkipReason::NotApplicable {
            reason: format!("unsupported or invalid image: {err}"),
        })
    })
}

pub fn recognize_image(
    backend: &dyn OcrBackend,
    image: &DynamicImage,
) -> Result<OcrResult, ExtractorError> {
    backend.recognize(image).map_err(|err| match err {
        OcrError::BackendUnavailable(reason) => ExtractorError::Skipped(SkipReason::NotApplicable {
            reason,
        }),
        OcrError::RecognitionFailed(message) => {
            ExtractorError::Skipped(SkipReason::NotApplicable { reason: message })
        }
    })
}

pub async fn emit_ocr_derivative(
    session: &mut dyn ExtractorSession,
    result: &OcrResult,
    config: &OcrExtractorConfig,
) -> Result<bool, ExtractorError> {
    let text = result.text.trim();
    if text.is_empty() {
        return Ok(false);
    }

    let spec = DerivedEvidenceSpec {
        id: "text".to_string(),
        content_type: Some("text/plain; charset=utf-8".to_string()),
        skip_primary_handlers: vec![primary_handler::METADATA.to_string()],
        properties: json!({
            "source_extractor": "ocr",
            "ocr_backend": result.backend,
            "language": config.languages,
        }),
    };

    session
        .add_evidence(spec, Bytes::from(text.as_bytes().to_vec()))
        .await
        .map_err(|err| meada_extractor::RetryableReason::TempIo {
            message: err.to_string(),
        })
        .map_err(ExtractorError::Retryable)?;

    Ok(true)
}
