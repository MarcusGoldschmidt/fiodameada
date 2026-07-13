use archive_extractor::{
    archive_extension_from_evidence, emit_archive_derivatives, extract_archive_entries, Limits,
};
use meada_extractor::{ExtractorError, ExtractorSession, FatalReason};

use crate::context::PrimaryContext;

pub async fn run(
    ctx: &PrimaryContext<'_>,
    session: &mut dyn ExtractorSession,
) -> Result<bool, ExtractorError> {
    let extension = archive_extension_from_evidence(&ctx.evidence.properties, &ctx.evidence.source_key);
    let limits = Limits {
        max_entries: ctx.config.archive.max_entries,
        max_entry_bytes: ctx.config.archive.max_entry_bytes,
    };

    let source_key = ctx.evidence.source_key.clone();
    let bytes = ctx.bytes.to_vec();
    let mime = ctx.mime.to_string();

    let (format, entries) = tokio::task::spawn_blocking(move || {
        extract_archive_entries(
            &bytes,
            extension.as_deref(),
            Some(mime.as_str()),
            &source_key,
            &limits,
        )
    })
    .await
    .map_err(|err| ExtractorError::Fatal(FatalReason::ParseError {
        message: format!("archive task failed: {err}"),
    }))??;

    if entries.is_empty() {
        return Ok(false);
    }

    emit_archive_derivatives(session, format, entries).await?;
    Ok(true)
}
