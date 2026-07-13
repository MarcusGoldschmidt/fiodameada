use std::sync::Arc;

use meada_extractor::{
    ArtifactGroup, ArtifactSpec, ArtifactValue, EvidenceInput, Extractor, ExtractorError,
    ExtractorSession, FatalReason, Pagination, PaginationKind, RetryableReason, local_path,
    read_bytes, resolve_content_source,
};
use meada_storage::StorageService;

mod extract;

pub use extract::{extract_metadata_from_bytes, extract_metadata_from_path};

pub struct MetadataExtractor {
    storage: Arc<dyn StorageService>,
}

impl MetadataExtractor {
    pub fn new(storage: Arc<dyn StorageService>) -> Self {
        Self { storage }
    }
}

pub fn metadata_artifact_spec(
    evidence_id: &str,
    value: meada_extractor::MetadataValue,
) -> meada_extractor::ArtifactSpec {
    ArtifactSpec {
        id: format!("{evidence_id}:metadata"),
        artifact_group: ArtifactGroup::new("METADATA"),
        value: ArtifactValue::metadata(value),
        content_type: Some("application/json".to_string()),
    }
}

#[async_trait::async_trait]
impl Extractor for MetadataExtractor {
    fn kind(&self) -> &'static str {
        "metadata"
    }

    async fn extract(
        &self,
        session: &mut dyn ExtractorSession,
        evidence: EvidenceInput,
        pagination: Pagination,
    ) -> Result<(), ExtractorError> {
        if pagination.kind != PaginationKind::None {
            return Err(ExtractorError::Fatal(FatalReason::UnsupportedPagination {
                kind: format!("expected none, got {:?}", pagination.kind),
            }));
        }

        let source = resolve_content_source(&evidence).ok_or_else(|| {
            ExtractorError::Fatal(FatalReason::NotFound {
                resource: format!("content for evidence {}", evidence.evidence_id),
            })
        })?;

        let source_key = evidence.source_key.clone();
        let value = if let Some(path) = local_path(&evidence) {
            let path = path.to_path_buf();
            tokio::task::spawn_blocking(move || extract_metadata_from_path(&path))
                .await
                .map_err(|err| ExtractorError::Fatal(FatalReason::ParseError {
                    message: format!("metadata extraction task failed: {err}"),
                }))??
        } else {
            let bytes = read_bytes(source, self.storage.as_ref())
                .await
                .map_err(|err| ExtractorError::Retryable(RetryableReason::TempIo {
                    message: err.to_string(),
                }))?;
            tokio::task::spawn_blocking(move || {
                extract_metadata_from_bytes(&bytes, &source_key)
            })
            .await
            .map_err(|err| ExtractorError::Fatal(FatalReason::ParseError {
                message: format!("metadata extraction task failed: {err}"),
            }))??
        };

        session
            .add_artifact_value(metadata_artifact_spec(&evidence.evidence_id, value))
            .await
            .map_err(ExtractorError::Retryable)?;

        Ok(())
    }
}
