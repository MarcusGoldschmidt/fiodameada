use meada_runtime::RuntimeError;
use meada_extractor::{ExtractorError, ExtractorSession, FatalReason};
use regex_extractor::extract_regex_artifacts;

use crate::context::PrimaryContext;

pub async fn run(
    ctx: &PrimaryContext<'_>,
    session: &mut dyn ExtractorSession,
) -> Result<bool, ExtractorError> {
    let artifacts = extract_regex_artifacts(
        &ctx.evidence.evidence_id,
        ctx.bytes,
        Some(ctx.mime),
        &ctx.evidence.properties,
        &ctx.config.regex,
    )
    .await
    .map_err(map_regex_error)?;

    if artifacts.is_empty() {
        return Ok(false);
    }

    for spec in artifacts {
        session
            .add_artifact_value(spec)
            .await
            .map_err(ExtractorError::Retryable)?;
    }

    Ok(true)
}

fn map_regex_error(err: RuntimeError) -> ExtractorError {
    ExtractorError::Fatal(FatalReason::ParseError {
        message: err.to_string(),
    })
}
