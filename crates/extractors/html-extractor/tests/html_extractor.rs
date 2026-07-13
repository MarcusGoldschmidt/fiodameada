use html_extractor::{HtmlExtractor, parse_html};
use meada_core::{ArtifactValue, HtmlExtractorConfig};
use meada_extractor::{
    DerivedEvidenceContent, EvidenceInput, Extractor, ExtractorError, ExtractorSession, Pagination,
    PaginationKind, SkipReason, testing::MockSession,
};
use meada_storage::{MemoryStorage, StorageService};
use std::sync::Arc;

fn html_evidence(storage_key: &str, bytes: &[u8]) -> EvidenceInput {
    EvidenceInput {
        evidence_id: "evidence:1".to_string(),
        source_key: "pages/report.html".to_string(),
        mime_type: Some("text/html; charset=utf-8".to_string()),
        size: bytes.len() as u64,
        properties: serde_json::json!({}),
        storage_key: Some(storage_key.to_string()),
        storage_size: Some(bytes.len() as u64),
        storage_content_type: Some("text/html; charset=utf-8".to_string()),
        local_path: None,
    }
}

#[tokio::test]
async fn html_extractor_emits_text_and_structure_artifacts() {
    let html = br#"<html><head><title>Report</title><meta name="author" content="Jane"></head>
<body><script>123.456.789-09</script><p>Contact cpf 987.654.321-00</p>
<a href="/docs/a.pdf">Download</a></body></html>"#;
    let storage: Arc<dyn StorageService> = Arc::new(MemoryStorage::new());
    let storage_key = "blobs/html-test";
    storage.store(storage_key, html).await.unwrap();

    let extractor = HtmlExtractor::new(
        Arc::clone(&storage),
        HtmlExtractorConfig::default(),
    );
    let evidence = html_evidence(storage_key, html);
    let pagination = Pagination::new("html:root", PaginationKind::None);
    let mut session = MockSession::new(pagination.clone(), evidence.clone(), 1024 * 1024);

    extractor
        .extract(&mut session, evidence, pagination)
        .await
        .unwrap();

    let result = session.into_result();
    assert_eq!(result.artifacts.len(), 1);
    let ArtifactValue::HtmlDocument { data } = &result.artifacts[0].value else {
        panic!("expected html document artifact");
    };
    assert_eq!(data.title.as_deref(), Some("Report"));
    assert_eq!(data.links.len(), 1);

    assert_eq!(result.evidences.len(), 1);
    let DerivedEvidenceContent::Inline { data } = &result.evidences[0].content else {
        panic!("expected inline derived evidence");
    };
    let text = std::str::from_utf8(data).unwrap();
    assert!(!text.contains("123.456.789-09"));
    assert!(text.contains("987.654.321-00"));
}

#[tokio::test]
async fn html_extractor_skips_non_html() {
    let storage: Arc<dyn StorageService> = Arc::new(MemoryStorage::new());
    storage.store("blobs/plain", b"hello").await.unwrap();
    let extractor = HtmlExtractor::new(Arc::clone(&storage), HtmlExtractorConfig::default());
    let evidence = EvidenceInput {
        evidence_id: "evidence:1".to_string(),
        source_key: "notes.txt".to_string(),
        mime_type: Some("text/plain".to_string()),
        size: 5,
        properties: serde_json::json!({}),
        storage_key: Some("blobs/plain".to_string()),
        storage_size: Some(5),
        storage_content_type: None,
        local_path: None,
    };

    let pagination = Pagination::new("html:root", PaginationKind::None);
    let mut session = MockSession::new(pagination.clone(), evidence.clone(), 1024);

    let err = extractor
        .extract(&mut session, evidence, pagination)
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        ExtractorError::Skipped(SkipReason::NotApplicable { .. })
    ));
}

#[test]
fn parse_html_rejects_empty_content() {
    let err = parse_html(b"<html></html>", Some("text/html")).unwrap_err();
    assert!(matches!(err, ExtractorError::Skipped(SkipReason::EmptyContent)));
}
