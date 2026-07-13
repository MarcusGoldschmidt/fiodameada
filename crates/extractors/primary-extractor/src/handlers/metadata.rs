use meada_extractor::{ExtractorError, ExtractorSession, RetryableReason};
use metadata_extractor::{extract_metadata_from_bytes, metadata_artifact_spec};

use crate::context::PrimaryContext;

pub async fn run(
    ctx: &PrimaryContext<'_>,
    session: &mut dyn ExtractorSession,
) -> Result<bool, ExtractorError> {
    let source_key = ctx.evidence.source_key.clone();
    let bytes = ctx.bytes.to_vec();

    let value =
        tokio::task::spawn_blocking(move || extract_metadata_from_bytes(&bytes, &source_key))
            .await
            .map_err(|err| {
                ExtractorError::Retryable(RetryableReason::TempIo {
                    message: format!("metadata task failed: {err}"),
                })
            })??;

    session
        .add_artifact_value(metadata_artifact_spec(&ctx.evidence.evidence_id, value))
        .await
        .map_err(ExtractorError::Retryable)?;

    Ok(true)
}
