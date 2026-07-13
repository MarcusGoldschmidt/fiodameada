use super::*;
use std::collections::HashMap;
use surrealdb::types::{SurrealValue, Value as SurrealValue_};

#[test]
fn job_status_serializes_as_pascal_case_string() {
    assert_eq!(
        JobStatus::Queued.into_value(),
        SurrealValue_::String("Queued".to_string())
    );
    assert_eq!(
        JobStatus::Retrying.into_value(),
        SurrealValue_::String("Retrying".to_string())
    );

    let parsed = JobStatus::from_value(SurrealValue_::String("Dead".to_string())).unwrap();
    assert_eq!(parsed, JobStatus::Dead);
}

#[test]
fn job_event_kind_serializes_as_pascal_case_string() {
    assert_eq!(
        JobEventKind::RetryScheduled.into_value(),
        SurrealValue_::String("RetryScheduled".to_string())
    );

    let parsed =
        JobEventKind::from_value(SurrealValue_::String("LeaseExpired".to_string())).unwrap();
    assert_eq!(parsed, JobEventKind::LeaseExpired);
}

#[test]
fn content_hash_from_bytes_produces_correct_lengths() {
    let hash = ContentHash::from_bytes(b"hello");
    assert_eq!(hash.md5.len(), 32);
    assert_eq!(hash.sha1.len(), 40);
    assert_eq!(hash.sha256.len(), 64);
    assert_eq!(hash.md5, "5d41402abc4b2a76b9719d911017c592");
}

#[test]
fn content_hash_from_read_matches_from_bytes() {
    let data = b"hello world from streaming reader";
    let from_bytes = ContentHash::from_bytes(data);
    let from_read = ContentHash::from_read(std::io::Cursor::new(data)).unwrap();
    assert_eq!(from_read, from_bytes);
}

#[test]
fn content_hash_digest_incremental_matches_from_bytes() {
    let data = b"hello world from streaming reader";
    let from_bytes = ContentHash::from_bytes(data);

    let mut digest = ContentHashDigest::new();
    digest.update(b"hello ");
    digest.update(b"world ");
    digest.update(b"from ");
    digest.update(b"streaming ");
    digest.update(b"reader");

    assert_eq!(digest.finish(), from_bytes);
}

#[test]
fn pagination_kind_serde_roundtrip() {
    let pagination = Pagination::new(
        "mock:1",
        PaginationKind::Page {
            page: 3,
            per_page: 50,
        },
    );
    let json = serde_json::to_string(&pagination).unwrap();
    let back: Pagination = serde_json::from_str(&json).unwrap();
    assert_eq!(back, pagination);
}

#[test]
fn source_config_folder_roundtrip() {
    let config = SourceConfig::folder("/data");
    let json = serde_json::to_string(&config).unwrap();
    let back: SourceConfig = serde_json::from_str(&json).unwrap();
    assert_eq!(back, config);
    assert_eq!(config.loader_kind(), "folder");
}

#[test]
fn artifact_value_metadata_serde_roundtrip() {
    let mut tags = HashMap::new();
    tags.insert(
        "Title".to_string(),
        MetadataTagEntry {
            value: "Test".to_string(),
            group: "PDF".to_string(),
        },
    );
    tags.insert(
        "Author".to_string(),
        MetadataTagEntry {
            value: "Author".to_string(),
            group: "PDF".to_string(),
        },
    );
    let value = ArtifactValue::metadata(MetadataValue { tags });
    let json = serde_json::to_string(&value).unwrap();
    let back: ArtifactValue = serde_json::from_str(&json).unwrap();
    assert_eq!(back, value);
    assert_eq!(value.artifact_key(), "metadata:full");
    assert_eq!(value.discriminant(), "metadata");
}

#[test]
fn artifact_value_uses_type_tag() {
    let mut tags = HashMap::new();
    tags.insert(
        "Title".to_string(),
        MetadataTagEntry {
            value: "Test".to_string(),
            group: "PDF".to_string(),
        },
    );
    let value = ArtifactValue::metadata(MetadataValue { tags });
    let json = serde_json::to_value(&value).unwrap();
    assert_eq!(json["type"], "Metadata");
    assert_eq!(json["tags"]["Title"]["value"], "Test");
    assert_eq!(json["tags"]["Title"]["group"], "PDF");
}

#[test]
fn artifact_value_regex_matches_roundtrip() {
    use crate::models::{ArtifactValue, RegexMatchEntry};

    let value = ArtifactValue::regex_matches(
        "CPF",
        vec![RegexMatchEntry {
            raw: "123.456.789-09".to_string(),
            normalized: Some("12345678909".to_string()),
            span_start: 0,
            span_end: 14,
        }],
    );
    let json = serde_json::to_string(&value).unwrap();
    let back: ArtifactValue = serde_json::from_str(&json).unwrap();
    assert_eq!(back, value);
    assert_eq!(back.artifact_key(), "regex:cpf");
    assert_eq!(back.discriminant(), "regex_matches");
}

#[test]
fn create_artifact_input_derives_artifact_key() {
    let input = CreateArtifactInput {
        case_id: surrealdb::types::RecordId::new("case", "1"),
        evidence_id: surrealdb::types::RecordId::new("evidence", "1"),
        artifact_group: ArtifactGroup::new("METADATA"),
        value: ArtifactValue::metadata(MetadataValue::default()),
        properties: serde_json::json!({}),
    };
    assert_eq!(input.artifact_key(), "metadata:full");
}

#[test]
fn job_payload_roundtrip() {
    let job = Job {
        id: surrealdb::types::RecordId::new("job", "1"),
        case_id: surrealdb::types::RecordId::new("case", "1"),
        topic: "test".to_string(),
        kind: KIND_FETCH_EVIDENCE.to_string(),
        status: JobStatus::Queued,
        payload: serde_json::json!({
            "case_id": "case:abc",
            "source_id": "source:abc",
            "source_key": "key-1"
        }),
        attempts: 0,
        max_attempts: 3,
        worker_id: None,
        leased_until: None,
        available_at: chrono::Utc::now(),
        last_error: None,
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
        started_at: None,
        duration_ms: None,
    };

    let payload: FetchEvidencePayload = parse_payload(&job).unwrap();
    assert_eq!(payload.case_id, "case:abc");
    assert_eq!(payload.source_id, "source:abc");
    assert_eq!(payload.source_key, "key-1");
}

#[test]
fn run_extractor_payload_roundtrip() {
    let payload = RunExtractorPayload {
        case_id: "case:1".to_string(),
        evidence_id: "evidence:1".to_string(),
        extractor_kind: ExtractorKind::Metadata,
    };

    let json = serde_json::to_string(&payload).unwrap();
    assert!(json.contains("\"metadata\""));

    let back: RunExtractorPayload = serde_json::from_str(&json).unwrap();
    assert_eq!(back, payload);
}
