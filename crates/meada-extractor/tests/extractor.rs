use std::collections::HashMap;
use std::time::Duration;

use chrono::Utc;
use meada_extractor::testing::MockSession;
use meada_extractor::{
    Artifact, ArtifactContent, ArtifactGroup, ArtifactSpec, ArtifactValue, DerivedEvidenceContent,
    DerivedEvidenceSpec, EvidenceInput, Extractor, ExtractorError, ExtractorSession, FatalReason,
    MetadataTagEntry, MetadataValue, Pagination, PaginationKind, RetryableReason, SkipReason,
};

fn evidence() -> EvidenceInput {
    EvidenceInput {
        evidence_id: "ev-1".to_string(),
        source_key: "docs/report.pdf".to_string(),
        mime_type: Some("application/pdf".to_string()),
        size: 1024,
        properties: serde_json::json!({}),
        storage_key: Some("blobs/abc123".to_string()),
        storage_size: Some(1024),
        storage_content_type: Some("application/pdf".to_string()),
        local_path: None,
    }
}

fn metadata_spec(id: &str, title: &str) -> ArtifactSpec {
    let mut tags = HashMap::new();
    tags.insert(
        "Title".to_string(),
        MetadataTagEntry {
            value: title.to_string(),
            group: "PDF".to_string(),
        },
    );
    ArtifactSpec {
        id: id.to_string(),
        artifact_group: ArtifactGroup::new("METADATA"),
        value: ArtifactValue::metadata(MetadataValue { tags }),
        content_type: Some("application/json".to_string()),
    }
}

struct MockExtractor;

#[async_trait::async_trait]
impl Extractor for MockExtractor {
    fn kind(&self) -> &'static str {
        "mock"
    }

    async fn extract(
        &self,
        session: &mut dyn ExtractorSession,
        _evidence: EvidenceInput,
        pagination: Pagination,
    ) -> Result<(), ExtractorError> {
        let PaginationKind::Page { page, .. } = pagination.kind else {
            return Err(ExtractorError::Fatal(FatalReason::UnsupportedPagination {
                kind: "expected page".to_string(),
            }));
        };

        session
            .add_artifact_value(metadata_spec("meta-1", "Doc A"))
            .await
            .map_err(ExtractorError::Retryable)?;
        session
            .add_artifact_value(metadata_spec("meta-2", "Doc B"))
            .await
            .map_err(ExtractorError::Retryable)?;

        session.add_child_page(
            "mock:next",
            PaginationKind::Page {
                page: page + 1,
                per_page: 1,
            },
        );

        Ok(())
    }
}

#[tokio::test]
async fn mock_extractor_produces_artifacts_and_next_page() {
    let pagination = Pagination::new(
        "mock:1",
        PaginationKind::Page {
            page: 1,
            per_page: 1,
        },
    );
    let mut session = MockSession::new(pagination.clone(), evidence(), 1024);

    MockExtractor
        .extract(&mut session, evidence(), pagination)
        .await
        .unwrap();

    let result = session.into_result();

    assert_eq!(result.artifacts.len(), 2);
    assert_eq!(result.pages.len(), 1);

    let first = &result.artifacts[0];
    assert!(matches!(first.value, ArtifactValue::Metadata { .. }));
    assert_eq!(first.artifact_key, "metadata:full");
    assert!(matches!(first.content, ArtifactContent::Json));

    let next = &result.pages[0];
    assert_eq!(next.parent_id.as_deref(), Some("mock:1"));
    assert_eq!(
        next.kind,
        PaginationKind::Page {
            page: 2,
            per_page: 1
        }
    );
}

#[tokio::test]
async fn add_evidence_prefixes_source_key_and_supports_inline_and_temp() {
    let pagination = Pagination::new("mock:1", PaginationKind::None);
    let mut session = MockSession::new(pagination, evidence(), 8);

    let derived = session
        .add_evidence(
            DerivedEvidenceSpec {
                id: "attachment.txt".to_string(),
                content_type: Some("text/plain".to_string()),
                properties: serde_json::json!({}),
                skip_primary_handlers: Vec::new(),
            },
            bytes::Bytes::from_static(b"small"),
        )
        .await
        .unwrap();

    assert_eq!(derived.source_key, "docs/report.pdf::attachment.txt");
    assert_eq!(derived.size, 5);

    let large = session
        .add_evidence(
            DerivedEvidenceSpec {
                id: "large.bin".to_string(),
                content_type: Some("application/octet-stream".to_string()),
                properties: serde_json::json!({}),
                skip_primary_handlers: Vec::new(),
            },
            bytes::Bytes::from(vec![0u8; 32]),
        )
        .await
        .unwrap();

    assert_eq!(large.source_key, "docs/report.pdf::large.bin");
    assert!(matches!(
        large.content,
        DerivedEvidenceContent::StoredTemp { .. }
    ));

    let result = session.into_result();
    assert_eq!(result.evidences.len(), 2);
}

#[tokio::test]
async fn add_artifact_value_produces_json_content() {
    let pagination = Pagination::new("mock:1", PaginationKind::None);
    let mut session = MockSession::new(pagination, evidence(), 1024);

    let artifact = session
        .add_artifact_value(metadata_spec("meta-1", "Test Title"))
        .await
        .unwrap();

    assert!(matches!(artifact.content, ArtifactContent::Json));
    assert!(artifact.size > 0);
    let ArtifactValue::Metadata { data } = &artifact.value else {
        panic!("Expected ArtifactValue::Metadata");
    };
    assert_eq!(data.tags["Title"].value, "Test Title");
}

#[tokio::test]
async fn unsupported_pagination_is_fatal() {
    let pagination = Pagination::new("mock:1", PaginationKind::IntCursor { cursor: 7 });
    let mut session = MockSession::new(pagination.clone(), evidence(), 1024);

    let err = MockExtractor
        .extract(&mut session, evidence(), pagination)
        .await
        .unwrap_err();
    assert!(err.is_fatal());
}

#[test]
fn pagination_kind_serde_roundtrip() {
    let kinds = vec![
        PaginationKind::Page {
            page: 3,
            per_page: 50,
        },
        PaginationKind::Cursor {
            cursor: "abc".to_string(),
        },
        PaginationKind::Struct {
            value: serde_json::json!({"offset": 10}),
        },
        PaginationKind::IntCursor { cursor: 42 },
        PaginationKind::FloatCursor { cursor: 1.5 },
        PaginationKind::CursorJson {
            json: r#"{"a":1}"#.to_string(),
        },
    ];

    for kind in kinds {
        let pagination = Pagination {
            key: "k".to_string(),
            parent_id: Some("parent".to_string()),
            kind: kind.clone(),
        };
        let json = serde_json::to_string(&pagination).unwrap();
        let back: Pagination = serde_json::from_str(&json).unwrap();
        assert_eq!(back.kind, kind);
        assert_eq!(back.parent_id.as_deref(), Some("parent"));
    }
}

#[test]
fn artifact_serde_roundtrip() {
    let mut tags = HashMap::new();
    tags.insert(
        "Title".to_string(),
        MetadataTagEntry {
            value: "Title".to_string(),
            group: "PDF".to_string(),
        },
    );
    let artifact = Artifact {
        id: "a-1".to_string(),
        artifact_key: "metadata:full".to_string(),
        artifact_group: ArtifactGroup::new("METADATA"),
        value: ArtifactValue::metadata(MetadataValue { tags }),
        content_type: None,
        size: 3,
        content: ArtifactContent::Json,
        created_at: Utc::now(),
    };
    let json = serde_json::to_string(&artifact).unwrap();
    let back: Artifact = serde_json::from_str(&json).unwrap();
    assert_eq!(back.id, artifact.id);
    assert_eq!(back.artifact_key, artifact.artifact_key);
    assert_eq!(back.value, artifact.value);
}

#[test]
fn error_group_helpers() {
    let skipped = ExtractorError::Skipped(SkipReason::EmptyContent);
    assert!(skipped.is_skipped());
    assert!(!skipped.is_retryable());
    assert!(!skipped.is_fatal());

    let retryable = ExtractorError::Retryable(RetryableReason::Timeout {
        operation: "ocr".to_string(),
    });
    assert!(retryable.is_retryable());

    let fatal = ExtractorError::Fatal(FatalReason::CorruptContent {
        message: "invalid pdf".to_string(),
    });
    assert!(fatal.is_fatal());
}

#[test]
fn retry_after_only_for_rate_limited() {
    let rate_limited = ExtractorError::Retryable(RetryableReason::RateLimited {
        retry_after: Some(Duration::from_secs(30)),
    });
    assert_eq!(rate_limited.retry_after(), Some(Duration::from_secs(30)));

    let timeout = ExtractorError::Retryable(RetryableReason::Timeout {
        operation: "read".to_string(),
    });
    assert_eq!(timeout.retry_after(), None);
}

#[test]
fn display_reason_is_readable() {
    let err = ExtractorError::Skipped(SkipReason::AlreadyExtracted {
        artifact_key: "metadata:full".to_string(),
    });
    assert_eq!(
        err.display_reason(),
        "skipped: already extracted: metadata:full"
    );
}
