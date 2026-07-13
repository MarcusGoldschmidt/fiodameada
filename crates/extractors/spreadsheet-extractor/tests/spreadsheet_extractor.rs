use spreadsheet_extractor::{SpreadsheetExtractor, parse_spreadsheet};
use meada_core::{ArtifactValue, MIME_CSV, SpreadsheetExtractorConfig};
use meada_extractor::{
    DerivedEvidenceContent, EvidenceInput, Extractor, ExtractorError, ExtractorSession, Pagination,
    PaginationKind, SkipReason, testing::MockSession,
};
use meada_storage::{MemoryStorage, StorageService};
use std::sync::Arc;

fn csv_evidence(storage_key: &str, bytes: &[u8]) -> EvidenceInput {
    EvidenceInput {
        evidence_id: "evidence:1".to_string(),
        source_key: "data/contacts.csv".to_string(),
        mime_type: Some(MIME_CSV.to_string()),
        size: bytes.len() as u64,
        properties: serde_json::json!({}),
        storage_key: Some(storage_key.to_string()),
        storage_size: Some(bytes.len() as u64),
        storage_content_type: Some(MIME_CSV.to_string()),
        local_path: None,
    }
}

#[tokio::test]
async fn spreadsheet_extractor_emits_text_and_structure_artifacts() {
    let csv = b"name,cpf\nJane,987.654.321-00\n";
    let storage: Arc<dyn StorageService> = Arc::new(MemoryStorage::new());
    let storage_key = "blobs/spreadsheet-test";
    storage.store(storage_key, csv).await.unwrap();

    let extractor = SpreadsheetExtractor::new(
        Arc::clone(&storage),
        SpreadsheetExtractorConfig::default(),
    );
    let evidence = csv_evidence(storage_key, csv);
    let pagination = Pagination::new("spreadsheet:root", PaginationKind::None);
    let mut session = MockSession::new(pagination.clone(), evidence.clone(), 1024 * 1024);

    extractor
        .extract(&mut session, evidence, pagination)
        .await
        .unwrap();

    let result = session.into_result();
    assert_eq!(result.artifacts.len(), 1);
    let ArtifactValue::SpreadsheetDocument { data } = &result.artifacts[0].value else {
        panic!("expected spreadsheet document artifact");
    };
    assert_eq!(data.sheets.len(), 1);
    assert_eq!(data.sheets[0].rows.len(), 2);

    assert_eq!(result.evidences.len(), 1);
    let DerivedEvidenceContent::Inline { data } = &result.evidences[0].content else {
        panic!("expected inline derived evidence");
    };
    let text = std::str::from_utf8(data).unwrap();
    assert!(text.contains("987.654.321-00"));
}

#[tokio::test]
async fn spreadsheet_extractor_skips_non_spreadsheet() {
    let storage: Arc<dyn StorageService> = Arc::new(MemoryStorage::new());
    storage.store("blobs/plain", b"hello").await.unwrap();
    let extractor =
        SpreadsheetExtractor::new(Arc::clone(&storage), SpreadsheetExtractorConfig::default());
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

    let pagination = Pagination::new("spreadsheet:root", PaginationKind::None);
    let mut session = MockSession::new(pagination.clone(), evidence.clone(), 1024 * 1024);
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
fn parse_spreadsheet_csv_rejects_empty_content() {
    let err = parse_spreadsheet(
        b"",
        MIME_CSV,
        &SpreadsheetExtractorConfig::default(),
    )
    .unwrap_err();
    assert!(matches!(
        err,
        ExtractorError::Skipped(SkipReason::EmptyContent)
    ));
}
