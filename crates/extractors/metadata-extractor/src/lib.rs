use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use exiftool_rs::{Error as ExifToolError, ExifTool};
use meada_extractor::{
    ArtifactGroup, ArtifactSpec, ArtifactValue, EvidenceInput, Extractor, ExtractorError,
    ExtractorSession, FatalReason, MetadataTagEntry, MetadataValue, Pagination, PaginationKind,
    RetryableReason, SkipReason, local_path, read_bytes, resolve_content_source,
};
use meada_storage::StorageService;

pub struct MetadataExtractor {
    storage: Arc<dyn StorageService>,
}

impl MetadataExtractor {
    pub fn new(storage: Arc<dyn StorageService>) -> Self {
        Self { storage }
    }
}

fn metadata_spec(evidence_id: &str, value: MetadataValue) -> ArtifactSpec {
    ArtifactSpec {
        id: format!("{evidence_id}:metadata"),
        artifact_group: ArtifactGroup::new("METADATA"),
        value: ArtifactValue::metadata(value),
        content_type: Some("application/json".to_string()),
    }
}

fn should_skip_tag(print_value: &str) -> bool {
    print_value.is_empty()
        || print_value.starts_with("(Binary")
        || print_value.starts_with("(Undefined")
}

fn tags_from_exiftool(tags: Vec<exiftool_rs::Tag>) -> MetadataValue {
    let mut map = HashMap::new();
    for tag in tags {
        if should_skip_tag(&tag.print_value) {
            continue;
        }
        map.insert(
            tag.name.clone(),
            MetadataTagEntry {
                value: tag.print_value,
                group: tag.group.family0,
            },
        );
    }
    MetadataValue { tags: map }
}

fn map_exiftool_error(err: ExifToolError) -> ExtractorError {
    match err {
        ExifToolError::UnsupportedFileType(reason) => ExtractorError::Skipped(SkipReason::NotApplicable {
            reason,
        }),
        other => {
            let message = other.to_string();
            let lower = message.to_ascii_lowercase();
            if lower.contains("password") || lower.contains("encrypt") {
                return ExtractorError::Skipped(SkipReason::NotApplicable {
                    reason: "encrypted file".to_string(),
                });
            }
            if lower.contains("corrupt") || lower.contains("invalid") {
                return ExtractorError::Fatal(FatalReason::CorruptContent { message });
            }
            ExtractorError::Fatal(FatalReason::ParseError { message })
        }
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
            tokio::task::spawn_blocking(move || {
                let et = ExifTool::new();
                let tags = et
                    .extract_info(&path)
                    .map_err(map_exiftool_error)?;
                Ok::<_, ExtractorError>(tags_from_exiftool(tags))
            })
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
                let et = ExifTool::new();
                let tags = et
                    .extract_info_from_bytes(&bytes, Path::new(&source_key))
                    .map_err(map_exiftool_error)?;
                Ok::<_, ExtractorError>(tags_from_exiftool(tags))
            })
            .await
            .map_err(|err| ExtractorError::Fatal(FatalReason::ParseError {
                message: format!("metadata extraction task failed: {err}"),
            }))??
        };

        session
            .add_artifact_value(metadata_spec(&evidence.evidence_id, value))
            .await
            .map_err(ExtractorError::Retryable)?;

        Ok(())
    }
}
