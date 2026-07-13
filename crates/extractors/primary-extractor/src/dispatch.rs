use archive_extractor::is_archive_evidence;
use meada_core::{ExtractorsConfig, is_office_document_mime, is_spreadsheet_mime, is_text_mime, primary_handler, primary_skip_handlers};
use meada_extractor::{ExtractorError, ExtractorSession};
use serde_json::Value;

use crate::context::PrimaryContext;
use crate::handlers::{archive, metadata, pdf, regex};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimaryHandler {
    Metadata,
    Archive,
    Pdf,
    Regex,
}

impl PrimaryHandler {
    pub fn id(self) -> &'static str {
        match self {
            Self::Metadata => primary_handler::METADATA,
            Self::Archive => primary_handler::ARCHIVE,
            Self::Pdf => primary_handler::PDF_TEXT,
            Self::Regex => primary_handler::REGEX,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandlerOutcome {
    Emitted,
    Skipped,
}

pub fn handlers_for_mime(
    mime: &str,
    config: &ExtractorsConfig,
    properties: &Value,
    bytes: &[u8],
    source_key: &str,
) -> Vec<PrimaryHandler> {
    let skip = primary_skip_handlers(properties);
    let mut handlers = Vec::new();

    if config.metadata.enabled && !skip.contains(primary_handler::METADATA) {
        handlers.push(PrimaryHandler::Metadata);
    }

    if config.archive.enabled
        && !skip.contains(primary_handler::ARCHIVE)
        && is_archive_evidence(Some(mime), source_key, bytes)
    {
        handlers.push(PrimaryHandler::Archive);
        return handlers;
    }

    if mime == "application/pdf" && config.pdf.enabled {
        let extract_text =
            config.pdf.extract_text && !skip.contains(primary_handler::PDF_TEXT);
        let extract_images =
            config.pdf.extract_images && !skip.contains(primary_handler::PDF_IMAGES);
        if extract_text || extract_images {
            handlers.push(PrimaryHandler::Pdf);
        }
        return handlers;
    }

    if is_text_mime(mime) && config.regex.enabled && !skip.contains(primary_handler::REGEX) {
        let html_handles_text = mime.starts_with("text/html")
            && config.html.enabled
            && config.html.extract_text;
        let spreadsheet_handles_text = is_spreadsheet_mime(mime)
            && config.spreadsheet.enabled
            && config.spreadsheet.extract_text;
        let office_handles_text = is_office_document_mime(mime)
            && config.office.enabled
            && config.office.extract_text;
        if !html_handles_text && !spreadsheet_handles_text && !office_handles_text {
            handlers.push(PrimaryHandler::Regex);
        }
    }

    handlers
}

pub async fn run_handler(
    handler: PrimaryHandler,
    ctx: &PrimaryContext<'_>,
    session: &mut dyn ExtractorSession,
) -> Result<HandlerOutcome, ExtractorError> {
    let result = match handler {
        PrimaryHandler::Metadata => metadata::run(ctx, session).await,
        PrimaryHandler::Archive => archive::run(ctx, session).await,
        PrimaryHandler::Pdf => pdf::run(ctx, session).await,
        PrimaryHandler::Regex => regex::run(ctx, session).await,
    };

    match result {
        Ok(true) => Ok(HandlerOutcome::Emitted),
        Ok(false) => Ok(HandlerOutcome::Skipped),
        Err(ExtractorError::Skipped(_)) => Ok(HandlerOutcome::Skipped),
        Err(err) => Err(err),
    }
}
