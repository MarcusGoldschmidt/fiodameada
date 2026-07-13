use meada_extractor::{ExtractorError, ExtractorSession, SkipReason};
use pdf_extractor::emit_pdf_derivatives;

use crate::context::PrimaryContext;

pub async fn run(
    ctx: &PrimaryContext<'_>,
    session: &mut dyn ExtractorSession,
) -> Result<bool, ExtractorError> {
    if ctx.mime != "application/pdf" {
        return Err(ExtractorError::Skipped(SkipReason::NotApplicable {
            reason: "not a PDF".to_string(),
        }));
    }

    emit_pdf_derivatives(session, ctx.bytes, &ctx.config.pdf).await
}
