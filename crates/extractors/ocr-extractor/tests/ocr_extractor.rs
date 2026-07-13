use std::sync::Arc;

use image::{ImageBuffer, Rgb};
use meada_core::OcrExtractorConfig;
use meada_extractor::testing::MockSession;
use meada_extractor::{
    EvidenceInput, Extractor, ExtractorError, Pagination, PaginationKind, SkipReason,
};
use meada_storage::{MemoryStorage, StorageService};
use ocr_extractor::{MockBackend, OcrExtractor};
use serde_json::json;

fn minimal_png_bytes() -> Vec<u8> {
    let img: ImageBuffer<Rgb<u8>, Vec<u8>> =
        ImageBuffer::from_fn(8, 8, |x, y| {
            if x + y < 4 {
                Rgb([255, 255, 255])
            } else {
                Rgb([0, 0, 0])
            }
        });
    let mut bytes = Vec::new();
    img.write_to(
        &mut std::io::Cursor::new(&mut bytes),
        image::ImageFormat::Png,
    )
    .expect("encode png");
    bytes
}

async fn image_evidence(bytes: &[u8], mime: &str) -> (EvidenceInput, Arc<MemoryStorage>) {
    let storage = Arc::new(MemoryStorage::new());
    let key = "blobs/test-image";
    storage.store(key, bytes).await.unwrap();

    let input = EvidenceInput {
        evidence_id: "evidence:1".to_string(),
        source_key: "photo.png".to_string(),
        storage_key: Some(key.to_string()),
        storage_size: Some(bytes.len() as u64),
        storage_content_type: Some(mime.to_string()),
        local_path: None,
        mime_type: Some(mime.to_string()),
        size: bytes.len() as u64,
        properties: json!({}),
    };

    (input, storage)
}

#[tokio::test]
async fn skips_non_image_evidence() {
    let (input, storage) = image_evidence(b"hello", "text/plain").await;
    let backend = Arc::new(MockBackend::new("text".to_string(), "eng"));
    let extractor = OcrExtractor::with_backend(
        storage,
        OcrExtractorConfig::default(),
        backend,
    );
    let mut session = MockSession::new(
        Pagination::new("ocr:root", PaginationKind::None),
        input.clone(),
        1024,
    );

    let err = extractor
        .extract(&mut session, input, Pagination::new("ocr:root", PaginationKind::None))
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        ExtractorError::Skipped(SkipReason::NotApplicable { .. })
    ));
}

#[tokio::test]
async fn emits_text_derivative_with_mock_backend() {
    let png = minimal_png_bytes();
    let (input, storage) = image_evidence(&png, "image/png").await;
    let backend = Arc::new(MockBackend::new(
        "contato joao@example.com".to_string(),
        "por+eng",
    ));
    let extractor = OcrExtractor::with_backend(
        storage,
        OcrExtractorConfig::default(),
        backend,
    );
    let mut session = MockSession::new(
        Pagination::new("ocr:root", PaginationKind::None),
        input.clone(),
        1024,
    );

    extractor
        .extract(&mut session, input, Pagination::new("ocr:root", PaginationKind::None))
        .await
        .expect("ocr extraction");

    let derived = session.evidences();
    assert_eq!(derived.len(), 1);
    assert_eq!(derived[0].id, "text");
    assert_eq!(
        derived[0].content_type.as_deref(),
        Some("text/plain; charset=utf-8")
    );
    assert_eq!(derived[0].properties["source_extractor"], json!("ocr"));
    assert_eq!(derived[0].properties["ocr_backend"], json!("mock"));
    assert_eq!(
        derived[0].properties["primary_skip_handlers"],
        json!(["metadata"])
    );
}

#[tokio::test]
async fn skips_when_mock_returns_empty_text() {
    let png = minimal_png_bytes();
    let (input, storage) = image_evidence(&png, "image/png").await;
    let backend = Arc::new(MockBackend::new("   ".to_string(), "eng"));
    let extractor = OcrExtractor::with_backend(
        storage,
        OcrExtractorConfig::default(),
        backend,
    );
    let mut session = MockSession::new(
        Pagination::new("ocr:root", PaginationKind::None),
        input.clone(),
        1024,
    );

    let err = extractor
        .extract(&mut session, input, Pagination::new("ocr:root", PaginationKind::None))
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        ExtractorError::Skipped(SkipReason::EmptyContent)
    ));
}

#[tokio::test]
async fn skips_when_image_exceeds_max_bytes() {
    let png = minimal_png_bytes();
    let (input, storage) = image_evidence(&png, "image/png").await;
    let backend = Arc::new(MockBackend::new("hello".to_string(), "eng"));
    let config = OcrExtractorConfig {
        max_image_bytes: 1,
        ..OcrExtractorConfig::default()
    };
    let extractor = OcrExtractor::with_backend(storage, config, backend);
    let mut session = MockSession::new(
        Pagination::new("ocr:root", PaginationKind::None),
        input.clone(),
        1024,
    );

    let err = extractor
        .extract(&mut session, input, Pagination::new("ocr:root", PaginationKind::None))
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        ExtractorError::Skipped(SkipReason::NotApplicable { .. })
    ));
}
