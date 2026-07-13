use bytes::Bytes;
use meada_core::{TranscriptionExtractorConfig, primary_handler};
use meada_extractor::{DerivedEvidenceSpec, ExtractorError, ExtractorSession};
use serde_json::json;

use crate::backend::TranscriptionResult;

pub fn is_transcribable_media(evidence: &meada_extractor::EvidenceInput) -> bool {
    evidence
        .mime_type
        .as_deref()
        .or(evidence.storage_content_type.as_deref())
        .is_some_and(|mime| mime.starts_with("audio/") || mime.starts_with("video/"))
}

pub fn media_filename(source_key: &str, mime: Option<&str>) -> String {
    let basename = source_key
        .rsplit('/')
        .next()
        .unwrap_or(source_key);
    if basename.contains('.') {
        return basename.to_string();
    }

    let extension = mime.and_then(extension_for_mime).unwrap_or("bin");
    format!("{basename}.{extension}")
}

fn extension_for_mime(mime: &str) -> Option<&'static str> {
    match mime {
        "audio/mpeg" => Some("mp3"),
        "audio/wav" | "audio/x-wav" => Some("wav"),
        "audio/ogg" => Some("ogg"),
        "audio/mp4" | "audio/x-m4a" => Some("m4a"),
        "audio/webm" => Some("webm"),
        "video/mp4" => Some("mp4"),
        "video/webm" => Some("webm"),
        "video/x-matroska" => Some("mkv"),
        "video/quicktime" => Some("mov"),
        "video/x-msvideo" => Some("avi"),
        _ => None,
    }
}

pub async fn emit_transcription_derivative(
    session: &mut dyn ExtractorSession,
    result: &TranscriptionResult,
    config: &TranscriptionExtractorConfig,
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
            "source_extractor": "transcription",
            "transcription_backend": result.backend,
            "model": config.model,
            "language": config.language,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_filename_preserves_existing_extension() {
        assert_eq!(media_filename("recordings/call.mp3", Some("audio/mpeg")), "call.mp3");
    }

    #[test]
    fn media_filename_adds_extension_from_mime() {
        assert_eq!(media_filename("clip", Some("video/mp4")), "clip.mp4");
    }
}
