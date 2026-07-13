use crate::docx;
use crate::odt;

use meada_core::{
    ArtifactGroup, ArtifactValue, MIME_DOCX, MIME_ODT, OfficeDocumentValue, OfficeExtractorConfig,
    is_office_document_mime, normalize_mime, primary_handler,
};
use meada_extractor::{ArtifactSpec, DerivedEvidenceSpec, ExtractorError, ExtractorSession};
use serde_json::json;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedOfficeDocument {
    pub title: Option<String>,
    pub paragraphs: Vec<String>,
    pub text: String,
}

pub fn parse_office_document(
    bytes: &[u8],
    mime: &str,
) -> Result<ParsedOfficeDocument, ExtractorError> {
    let mime = normalize_mime(mime);
    let (title, paragraphs) = match mime {
        MIME_DOCX => docx::parse_docx(bytes)?,
        MIME_ODT => odt::parse_odt(bytes)?,
        _ => {
            return Err(meada_extractor::SkipReason::NotApplicable {
                reason: format!("unsupported office mime: {mime}"),
            }
            .into());
        }
    };

    if paragraphs.is_empty() {
        return Err(meada_extractor::SkipReason::EmptyContent.into());
    }

    let text = paragraphs.join("\n");
    Ok(ParsedOfficeDocument {
        title,
        paragraphs,
        text,
    })
}

pub async fn emit_office_outputs(
    session: &mut dyn ExtractorSession,
    parsed: &ParsedOfficeDocument,
    config: &OfficeExtractorConfig,
) -> Result<bool, ExtractorError> {
    let mut emitted = false;

    if config.extract_structure {
        let spec = ArtifactSpec {
            id: "document".to_string(),
            artifact_group: ArtifactGroup::new("OFFICE"),
            value: ArtifactValue::office_document(OfficeDocumentValue {
                title: parsed.title.clone(),
                paragraphs: parsed.paragraphs.clone(),
            }),
            content_type: None,
        };

        session
            .add_artifact_value(spec)
            .await
            .map_err(|err| meada_extractor::RetryableReason::TempIo {
                message: err.to_string(),
            })
            .map_err(ExtractorError::Retryable)?;
        emitted = true;
    }

    if config.extract_text {
        let text = parsed.text.trim();
        if !text.is_empty() {
            let spec = DerivedEvidenceSpec {
                id: "text".to_string(),
                content_type: Some("text/plain; charset=utf-8".to_string()),
                skip_primary_handlers: vec![primary_handler::METADATA.to_string()],
                properties: json!({
                    "source_extractor": "office",
                    "title": parsed.title,
                }),
            };

            session
                .add_evidence(spec, bytes::Bytes::from(text.as_bytes().to_vec()))
                .await
                .map_err(|err| meada_extractor::RetryableReason::TempIo {
                    message: err.to_string(),
                })
                .map_err(ExtractorError::Retryable)?;
            emitted = true;
        }
    }

    Ok(emitted)
}

pub fn office_mime(evidence: &meada_extractor::EvidenceInput) -> Option<&str> {
    evidence
        .mime_type
        .as_deref()
        .or(evidence.storage_content_type.as_deref())
        .filter(|mime| is_office_document_mime(mime))
}
