use std::sync::Arc;

use meada_core::{ExtractorsConfig, PRIMARY_SKIP_HANDLERS_KEY, PdfExtractorConfig, RegexExtractorConfig, primary_handler};
use meada_extractor::testing::MockSession;
use meada_extractor::{EvidenceInput, Extractor, Pagination, PaginationKind};
use meada_storage::{MemoryStorage, StorageService};
use primary_extractor::primary_handlers_for_mime;
use serde_json::json;

async fn evidence_input(
    mime: &str,
    bytes: &[u8],
    properties: serde_json::Value,
) -> (EvidenceInput, Arc<MemoryStorage>) {
    let storage = Arc::new(MemoryStorage::new());
    let key = "blobs/test";
    storage.store(key, bytes).await.unwrap();

    let input = EvidenceInput {
        evidence_id: "evidence:1".to_string(),
        source_key: "doc.bin".to_string(),
        storage_key: Some(key.to_string()),
        storage_size: Some(bytes.len() as u64),
        storage_content_type: Some(mime.to_string()),
        local_path: None,
        mime_type: Some(mime.to_string()),
        size: bytes.len() as u64,
        properties,
    };

    (input, storage)
}

#[test]
fn handlers_for_pdf_include_metadata_and_pdf() {
    let config = ExtractorsConfig::default();
    let pdf = b"%PDF-1.4\n%%EOF";
    let handlers = primary_handlers_for_mime(
        "application/pdf",
        &config,
        &json!({}),
        pdf,
        "doc.pdf",
    );

    let ids: Vec<_> = handlers.iter().map(|handler| handler.id()).collect();
    assert!(ids.contains(&primary_handler::METADATA));
    assert!(ids.contains(&primary_handler::PDF_TEXT));
}

#[test]
fn handlers_for_text_include_metadata_and_regex() {
    let config = ExtractorsConfig::default();
    let handlers = primary_handlers_for_mime(
        "text/plain",
        &config,
        &json!({}),
        b"hello",
        "notes.txt",
    );

    let ids: Vec<_> = handlers.iter().map(|handler| handler.id()).collect();
    assert!(ids.contains(&primary_handler::METADATA));
    assert!(ids.contains(&primary_handler::REGEX));
}

#[test]
fn handlers_for_csv_skip_regex_when_spreadsheet_extract_text_enabled() {
    let config = ExtractorsConfig::default();
    let handlers = primary_handlers_for_mime(
        meada_core::MIME_CSV,
        &config,
        &json!({}),
        b"name,cpf\nJane,987.654.321-00\n",
        "data/contacts.csv",
    );

    let ids: Vec<_> = handlers.iter().map(|handler| handler.id()).collect();
    assert!(ids.contains(&primary_handler::METADATA));
    assert!(!ids.contains(&primary_handler::REGEX));
}

#[test]
fn handlers_skip_metadata_when_tagged() {
    let config = ExtractorsConfig::default();
    let properties = json!({
        PRIMARY_SKIP_HANDLERS_KEY: [primary_handler::METADATA]
    });
    let handlers = primary_handlers_for_mime(
        "text/plain",
        &config,
        &properties,
        b"cpf 123.456.789-09",
        "doc.pdf::text",
    );

    let ids: Vec<_> = handlers.iter().map(|handler| handler.id()).collect();
    assert!(!ids.contains(&primary_handler::METADATA));
    assert!(ids.contains(&primary_handler::REGEX));
}

#[tokio::test]
async fn primary_extractor_runs_regex_only_for_pdf_text_child_properties() {
    let content = b"cpf 123.456.789-09";
    let properties = json!({
        PRIMARY_SKIP_HANDLERS_KEY: [primary_handler::METADATA],
        "extracted_text": true,
        "source_extractor": "pdf",
    });
    let (input, storage) = evidence_input("text/plain", content, properties).await;
    let extractor = primary_extractor::PrimaryExtractor::new(storage, ExtractorsConfig::default());
    let mut session = MockSession::new(
        Pagination::new("primary:root", PaginationKind::None),
        input.clone(),
        1024,
    );

    extractor
        .extract(
            &mut session,
            input,
            Pagination::new("primary:root", PaginationKind::None),
        )
        .await
        .expect("primary extraction");

    assert!(session.artifacts().iter().any(|artifact| {
        artifact.artifact_group.as_str() == "CPF"
    }));
    assert!(
        !session
            .artifacts()
            .iter()
            .any(|artifact| artifact.artifact_group.as_str() == "METADATA")
    );
}

#[tokio::test]
async fn primary_extractor_respects_disabled_regex_config() {
    let content = b"cpf 123.456.789-09";
    let (input, storage) = evidence_input("text/plain", content, json!({})).await;
    let config = ExtractorsConfig {
        regex: RegexExtractorConfig {
            enabled: false,
            ..RegexExtractorConfig::default()
        },
        ..ExtractorsConfig::default()
    };
    let extractor = primary_extractor::PrimaryExtractor::new(storage, config);
    let mut session = MockSession::new(
        Pagination::new("primary:root", PaginationKind::None),
        input.clone(),
        1024,
    );

    let result = extractor
        .extract(
            &mut session,
            input,
            Pagination::new("primary:root", PaginationKind::None),
        )
        .await;

    if result.is_ok() {
        assert!(
            session
                .artifacts()
                .iter()
                .any(|artifact| artifact.artifact_group.as_str() == "METADATA")
        );
    }

    assert!(
        !session
            .artifacts()
            .iter()
            .any(|artifact| artifact.artifact_group.as_str() == "CPF")
    );
}

#[tokio::test]
async fn primary_extractor_respects_disabled_pdf_images() {
    let pdf = include_bytes!("../../pdf-extractor/tests/fixtures/with_image.pdf");
    let (input, storage) = evidence_input("application/pdf", pdf, json!({})).await;
    let config = ExtractorsConfig {
        pdf: PdfExtractorConfig {
            extract_images: false,
            ..PdfExtractorConfig::default()
        },
        ..ExtractorsConfig::default()
    };
    let extractor = primary_extractor::PrimaryExtractor::new(storage, config);
    let mut session = MockSession::new(
        Pagination::new("primary:root", PaginationKind::None),
        input.clone(),
        1024,
    );

    extractor
        .extract(
            &mut session,
            input,
            Pagination::new("primary:root", PaginationKind::None),
        )
        .await
        .expect("primary pdf extraction");

    assert!(
        session
            .evidences()
            .iter()
            .all(|evidence| !evidence.id.starts_with("image/"))
    );
}
