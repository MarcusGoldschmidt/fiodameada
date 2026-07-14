use meada_core::{RagConfig, RuntimeError};
use meada_db::cases;
use surrealdb::types::RecordId;

use crate::context::WorkerContext;

#[tracing::instrument(skip(ctx))]
pub async fn get_rag_config(
    ctx: &WorkerContext,
    case_id: &RecordId,
) -> Result<RagConfig, RuntimeError> {
    let config = cases::get_case(&ctx.db, case_id)
        .await
        .map_err(RuntimeError::from)?
        .map(|case| RagConfig::from_metadata(&case.metadata))
        .unwrap_or_default();

    Ok(config)
}
