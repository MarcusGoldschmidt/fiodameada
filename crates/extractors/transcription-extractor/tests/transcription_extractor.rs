use std::sync::Arc;

use meada_core::TranscriptionExtractorConfig;
use meada_extractor::testing::MockSession;
use meada_extractor::{
    DerivedEvidenceContent, EvidenceInput, Extractor, ExtractorError, Pagination, PaginationKind,
    SkipReason,
};
use meada_storage::{MemoryStorage, StorageService};
use transcription_extractor::{MockBackend, TranscriptionExtractor};
use serde_json::json;

async fn media_evidence(bytes: &[u8], mime: &str, source_key: &str) -> (EvidenceInput, Arc<MemoryStorage>) {
    let storage = Arc::new(MemoryStorage::new());
    let key = "blobs/test-media";
    storage.store(key, bytes).await.unwrap();

    let input = EvidenceInput {
        evidence_id: "evidence:1".to_string(),
        source_key: source_key.to_string(),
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
async fn skips_non_media_evidence() {
    let (input, storage) = media_evidence(b"hello", "text/plain", "note.txt").await;
    let backend = Arc::new(MockBackend::new(
        "text".to_string(),
        "pt",
        "mock-model",
    ));
    let extractor = TranscriptionExtractor::with_backend(
        storage,
        TranscriptionExtractorConfig {
            enabled: true,
            ..TranscriptionExtractorConfig::default()
        },
        backend,
    );
    let mut session = MockSession::new(
        Pagination::new("transcription:root", PaginationKind::None),
        input.clone(),
        1024,
    );

    let err = extractor
        .extract(
            &mut session,
            input,
            Pagination::new("transcription:root", PaginationKind::None),
        )
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        ExtractorError::Skipped(SkipReason::NotApplicable { .. })
    ));
}

#[tokio::test]
async fn emits_text_derivative_with_mock_backend() {
    let (input, storage) = media_evidence(b"fake-audio", "audio/mpeg", "call.mp3").await;
    let backend = Arc::new(MockBackend::new(
        "contato joao@example.com cpf 123.456.789-09".to_string(),
        "pt",
        "Systran/faster-whisper-small",
    ));
    let extractor = TranscriptionExtractor::with_backend(
        storage,
        TranscriptionExtractorConfig {
            enabled: true,
            ..TranscriptionExtractorConfig::default()
        },
        backend,
    );
    let mut session = MockSession::new(
        Pagination::new("transcription:root", PaginationKind::None),
        input.clone(),
        1024,
    );

    extractor
        .extract(
            &mut session,
            input,
            Pagination::new("transcription:root", PaginationKind::None),
        )
        .await
        .unwrap();

    let derived = session.evidences();
    assert_eq!(derived.len(), 1);
    assert_eq!(derived[0].id, "text");
    assert_eq!(
        derived[0].content_type.as_deref(),
        Some("text/plain; charset=utf-8")
    );
    let DerivedEvidenceContent::Inline { data } = &derived[0].content else {
        panic!("expected inline derived evidence");
    };
    let text = String::from_utf8(data.to_vec()).unwrap();
    assert!(text.contains("joao@example.com"));
}

#[tokio::test]
async fn skips_when_disabled() {
    let (input, storage) = media_evidence(b"fake-audio", "audio/mpeg", "call.mp3").await;
    let backend = Arc::new(MockBackend::new("text".to_string(), "pt", "model"));
    let extractor = TranscriptionExtractor::with_backend(
        storage,
        TranscriptionExtractorConfig {
            enabled: false,
            ..TranscriptionExtractorConfig::default()
        },
        backend,
    );
    let mut session = MockSession::new(
        Pagination::new("transcription:root", PaginationKind::None),
        input.clone(),
        1024,
    );

    let err = extractor
        .extract(
            &mut session,
            input,
            Pagination::new("transcription:root", PaginationKind::None),
        )
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        ExtractorError::Skipped(SkipReason::NotApplicable { .. })
    ));
}
