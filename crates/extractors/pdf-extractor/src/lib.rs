mod images;
pub mod text;

// TODO: ocr-extractor — extrair texto de evidências image/* (derivadas ou nativas)
// TODO: considerar renderização de página inteira como imagem (requer pdfium, fora do escopo)

use std::sync::Arc;

use bytes::Bytes;
use meada_core::{PdfExtractorConfig, primary_handler};
use meada_extractor::{
    DerivedEvidenceSpec, EvidenceInput, Extractor, ExtractorError, ExtractorSession, Pagination,
    RetryableReason, SkipReason, read_bytes, resolve_content_source,
};
use meada_storage::StorageService;
use serde_json::json;

pub use images::{ExtractedImage, extract_images};
pub use text::extract_text;

pub struct PdfExtractor {
    storage: Arc<dyn StorageService>,
    config: PdfExtractorConfig,
}

impl PdfExtractor {
    pub fn new(storage: Arc<dyn StorageService>, config: PdfExtractorConfig) -> Self {
        Self { storage, config }
    }
}

fn is_pdf(evidence: &EvidenceInput) -> bool {
    evidence.mime_type.as_deref() == Some("application/pdf")
        || evidence.storage_content_type.as_deref() == Some("application/pdf")
}

pub async fn emit_pdf_derivatives(
    session: &mut dyn ExtractorSession,
    bytes: &[u8],
    config: &PdfExtractorConfig,
) -> Result<bool, ExtractorError> {
    let mut emitted = false;

    if config.extract_text {
        if let Some((text, page_count)) = extract_text(bytes) {
            let spec = DerivedEvidenceSpec {
                id: "text".to_string(),
                content_type: Some("text/plain; charset=utf-8".to_string()),
                skip_primary_handlers: vec![primary_handler::METADATA.to_string()],
                properties: json!({
                    "extracted_text": true,
                    "source_extractor": "pdf",
                    "page_count": page_count,
                }),
            };

            session
                .add_evidence(spec, Bytes::from(text.into_bytes()))
                .await
                .map_err(ExtractorError::Retryable)?;
            emitted = true;
        }
    }

    if config.extract_images {
        for image in extract_images(bytes) {
            let spec = DerivedEvidenceSpec {
                id: format!("image/{}", image.image_index),
                content_type: Some(image.content_type.clone()),
                skip_primary_handlers: vec![primary_handler::METADATA.to_string()],
                properties: json!({
                    "source_extractor": "pdf",
                    "image_index": image.image_index,
                    "page": image.page,
                    "pdf_filter": image.pdf_filter,
                    "width": image.width,
                    "height": image.height,
                }),
            };

            session
                .add_evidence(spec, Bytes::from(image.data))
                .await
                .map_err(ExtractorError::Retryable)?;
            emitted = true;
        }
    }

    Ok(emitted)
}

#[async_trait::async_trait]
impl Extractor for PdfExtractor {
    fn kind(&self) -> &'static str {
        "pdf"
    }

    async fn extract(
        &self,
        session: &mut dyn ExtractorSession,
        evidence: EvidenceInput,
        _pagination: Pagination,
    ) -> Result<(), ExtractorError> {
        if !is_pdf(&evidence) {
            return Err(ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "not a PDF".to_string(),
            }));
        }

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

        if !emit_pdf_derivatives(session, &bytes, &self.config).await? {
            return Err(ExtractorError::Skipped(SkipReason::NotApplicable {
                reason: "no text or images extracted from PDF".to_string(),
            }));
        }

        Ok(())
    }
}
