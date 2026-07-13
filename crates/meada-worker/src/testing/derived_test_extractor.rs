use std::sync::Arc;

use bytes::Bytes;
use meada_extractor::{
    DerivedEvidenceSpec, EvidenceInput, Extractor, ExtractorError, ExtractorSession, Pagination,
    PaginationKind, RetryableReason, open_reader, resolve_content_source,
};
use meada_storage::StorageService;
use tokio::io::AsyncReadExt;

/// Extractor de teste: lê o blob da evidência pai e registra uma evidência filha.
pub struct DerivedTestExtractor {
    storage: Arc<dyn StorageService>,
}

impl DerivedTestExtractor {
    pub fn new(storage: Arc<dyn StorageService>) -> Self {
        Self { storage }
    }
}

#[async_trait::async_trait]
impl Extractor for DerivedTestExtractor {
    fn kind(&self) -> &'static str {
        "derived-test"
    }

    async fn extract(
        &self,
        session: &mut dyn ExtractorSession,
        evidence: EvidenceInput,
        pagination: Pagination,
    ) -> Result<(), ExtractorError> {
        if pagination.kind != PaginationKind::None {
            return Err(ExtractorError::Fatal(meada_extractor::FatalReason::UnsupportedPagination {
                kind: format!("{:?}", pagination.kind),
            }));
        }

        let source = resolve_content_source(&evidence).ok_or_else(|| {
            ExtractorError::Skipped(meada_extractor::SkipReason::NotApplicable {
                reason: "no content".to_string(),
            })
        })?;

        let mut reader = open_reader(source, self.storage.as_ref())
            .await
            .map_err(|e| ExtractorError::Retryable(RetryableReason::TempIo {
                message: e.to_string(),
            }))?;

        let mut data = Vec::new();
        reader
            .read_to_end(&mut data)
            .await
            .map_err(|e| ExtractorError::Retryable(RetryableReason::TempIo {
                message: e.to_string(),
            }))?;

        session
            .add_evidence(
                DerivedEvidenceSpec {
                    id: "child.txt".to_string(),
                    content_type: Some("text/plain".to_string()),
                    properties: serde_json::json!({ "derived": true }),
                    skip_primary_handlers: Vec::new(),
                },
                Bytes::from(data),
            )
            .await
            .map_err(ExtractorError::Retryable)?;

        Ok(())
    }
}
