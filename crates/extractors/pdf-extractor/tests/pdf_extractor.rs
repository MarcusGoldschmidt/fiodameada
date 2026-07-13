use std::sync::Arc;

use meada_core::PdfExtractorConfig;
use meada_extractor::testing::MockSession;
use meada_extractor::{
    EvidenceInput, Extractor, ExtractorError, Pagination, PaginationKind, SkipReason,
};
use meada_storage::{MemoryStorage, StorageService};
use serde_json::json;

async fn evidence_input(mime: &str, bytes: &[u8]) -> (EvidenceInput, Arc<MemoryStorage>, String) {
    let storage = Arc::new(MemoryStorage::new());
    let key = "blobs/test";
    storage.store(key, bytes).await.unwrap();

    let input = EvidenceInput {
        evidence_id: "evidence:1".to_string(),
        source_key: "doc.pdf".to_string(),
        storage_key: Some(key.to_string()),
        storage_size: Some(bytes.len() as u64),
        storage_content_type: Some(mime.to_string()),
        local_path: None,
        mime_type: Some(mime.to_string()),
        size: bytes.len() as u64,
        properties: json!({}),
    };

    (input, storage, key.to_string())
}

fn default_extractor(storage: Arc<MemoryStorage>) -> pdf_extractor::PdfExtractor {
    pdf_extractor::PdfExtractor::new(storage, PdfExtractorConfig::default())
}

#[tokio::test]
async fn skips_non_pdf_evidence() {
    let (input, storage, _) = evidence_input("text/plain", b"hello").await;
    let extractor = default_extractor(storage);
    let mut session = MockSession::new(
        Pagination::new("pdf:root", PaginationKind::None),
        input.clone(),
        1024,
    );

    let err = extractor
        .extract(&mut session, input, Pagination::new("pdf:root", PaginationKind::None))
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        ExtractorError::Skipped(SkipReason::NotApplicable { .. })
    ));
}

#[tokio::test]
async fn skips_invalid_pdf_bytes() {
    let (input, storage, _) = evidence_input("application/pdf", b"%PDF-1.4\nnot a real pdf").await;
    let extractor = default_extractor(storage);
    let mut session = MockSession::new(
        Pagination::new("pdf:root", PaginationKind::None),
        input.clone(),
        1024,
    );

    let err = extractor
        .extract(&mut session, input, Pagination::new("pdf:root", PaginationKind::None))
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        ExtractorError::Skipped(SkipReason::NotApplicable { .. })
    ));
}

#[tokio::test]
async fn extracts_text_from_minimal_pdf() {
    let pdf = include_bytes!("fixtures/minimal.pdf");
    let (input, storage, _) = evidence_input("application/pdf", pdf).await;
    let extractor = default_extractor(storage);
    let mut session = MockSession::new(
        Pagination::new("pdf:root", PaginationKind::None),
        input.clone(),
        1024,
    );

    extractor
        .extract(&mut session, input, Pagination::new("pdf:root", PaginationKind::None))
        .await
        .expect("expected pdf extraction");

    let evidences = session.evidences();
    assert!(!evidences.is_empty());
    let text_evidence = evidences
        .iter()
        .find(|evidence| evidence.id == "text")
        .expect("text derived evidence");
    assert_eq!(
        text_evidence.content_type.as_deref(),
        Some("text/plain; charset=utf-8")
    );
    assert_eq!(text_evidence.properties["extracted_text"], json!(true));
    assert_eq!(
        text_evidence.properties["primary_skip_handlers"],
        json!(["metadata"])
    );

    if let meada_extractor::DerivedEvidenceContent::Inline { data } = &text_evidence.content {
        let text = String::from_utf8_lossy(data);
        assert!(text.contains("Hello PDF"));
    } else {
        panic!("expected inline text content");
    }
}

#[tokio::test]
async fn emits_image_evidence_when_pdf_has_embedded_image() {
    let pdf = include_bytes!("fixtures/with_image.pdf");
    let (input, storage, _) = evidence_input("application/pdf", pdf).await;
    let extractor = default_extractor(storage);
    let mut session = MockSession::new(
        Pagination::new("pdf:root", PaginationKind::None),
        input.clone(),
        1024,
    );

    extractor
        .extract(&mut session, input, Pagination::new("pdf:root", PaginationKind::None))
        .await
        .expect("expected pdf extraction with image");

    let image = session
        .evidences()
        .iter()
        .find(|evidence| evidence.id.starts_with("image/"))
        .expect("image derived evidence");

    assert!(
        image
            .content_type
            .as_deref()
            .is_some_and(|mime| mime.starts_with("image/"))
    );
    assert_eq!(image.properties["source_extractor"], json!("pdf"));
}

#[tokio::test]
async fn skips_image_derivations_when_extract_images_disabled() {
    let pdf = include_bytes!("fixtures/with_image.pdf");
    let (input, storage, _) = evidence_input("application/pdf", pdf).await;
    let config = PdfExtractorConfig {
        extract_images: false,
        ..PdfExtractorConfig::default()
    };
    let extractor = pdf_extractor::PdfExtractor::new(storage, config);
    let mut session = MockSession::new(
        Pagination::new("pdf:root", PaginationKind::None),
        input.clone(),
        1024,
    );

    extractor
        .extract(&mut session, input, Pagination::new("pdf:root", PaginationKind::None))
        .await
        .expect("expected pdf text extraction");

    assert!(
        session
            .evidences()
            .iter()
            .all(|evidence| !evidence.id.starts_with("image/"))
    );
}
