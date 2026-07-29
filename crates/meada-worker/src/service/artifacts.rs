use meada_core::{CreateArtifactInput, FatalReason, IndexEmbeddingsPayloadValue, RuntimeError};
use meada_db::artifacts;
use meada_extractor::{Artifact, ArtifactContent};
use surrealdb::types::RecordId;

use crate::context::WorkerContext;
use crate::record_id_to_string;
use crate::service::index_embeddings::enqueue_index_embeddings;
use crate::service::rag_config::get_rag_config;

#[tracing::instrument(skip(ctx, artifacts_list), fields(artifacts_count = artifacts_list.len()))]
pub async fn persist_artifacts(
    ctx: &WorkerContext,
    case_id: &RecordId,
    evidence_id: &RecordId,
    artifacts_list: &[Artifact],
) -> Result<(), RuntimeError> {
    if artifacts_list.is_empty() {
        return Ok(());
    }

    let rag_config = get_rag_config(ctx, case_id).await.ok();

    let existing = artifacts::list_artifacts_by_evidence(&ctx.db, evidence_id)
        .await
        .map_err(RuntimeError::from)?;
    let existing_keys: std::collections::HashSet<_> =
        existing.iter().map(|a| a.artifact_key.clone()).collect();

    for artifact in artifacts_list {
        if existing_keys.contains(&artifact.artifact_key) {
            continue;
        }

        match &artifact.content {
            ArtifactContent::Json => {
                let created = artifacts::create_artifact(
                    &ctx.db,
                    CreateArtifactInput {
                        case_id: case_id.clone(),
                        evidence_id: evidence_id.clone(),
                        artifact_group: artifact.artifact_group.clone(),
                        value: artifact.value.clone(),
                        properties: serde_json::json!({}),
                    },
                )
                .await
                .map_err(RuntimeError::from)?;

                if rag_config.as_ref().is_some_and(|cfg| cfg.enabled) {
                    enqueue_index_embeddings(
                        ctx,
                        case_id,
                        IndexEmbeddingsPayloadValue::Artifact {
                            case_id: record_id_to_string(case_id),
                            evidence_id: record_id_to_string(&created.evidence_id),
                            artifact_id: record_id_to_string(&created.id),
                        },
                    )
                    .await?;
                }
            }
            ArtifactContent::Inline { .. } | ArtifactContent::StoredTemp { .. } => {
                return Err(RuntimeError::Fatal(FatalReason::UnsupportedFormat {
                    format: "blob artifact persistence not implemented".to_string(),
                }));
            }
        }
    }

    Ok(())
}
