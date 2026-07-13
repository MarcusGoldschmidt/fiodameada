use std::io::{Cursor, Write};

use office_extractor::OfficeExtractor;
use meada_core::{ArtifactValue, MIME_DOCX, OfficeExtractorConfig};
use meada_extractor::{
    DerivedEvidenceContent, EvidenceInput, Extractor, ExtractorError, ExtractorSession, Pagination,
    PaginationKind, SkipReason, testing::MockSession,
};
use meada_storage::{MemoryStorage, StorageService};
use std::sync::Arc;
use zip::write::SimpleFileOptions;
use zip::{ZipWriter, write::FileOptions};

fn build_docx(document_xml: &str) -> Vec<u8> {
    let mut buffer = Vec::new();
    {
        let mut zip = ZipWriter::new(Cursor::new(&mut buffer));
        let options: FileOptions<'_, ()> = SimpleFileOptions::default();
        zip.start_file("word/document.xml", options).unwrap();
        zip.write_all(document_xml.as_bytes()).unwrap();
        zip.finish().unwrap();
    }
    buffer
}

fn docx_evidence(storage_key: &str, bytes: &[u8]) -> EvidenceInput {
    EvidenceInput {
        evidence_id: "evidence:1".to_string(),
        source_key: "docs/report.docx".to_string(),
        mime_type: Some(MIME_DOCX.to_string()),
        size: bytes.len() as u64,
        properties: serde_json::json!({}),
        storage_key: Some(storage_key.to_string()),
        storage_size: Some(bytes.len() as u64),
        storage_content_type: Some(MIME_DOCX.to_string()),
        local_path: None,
    }
}

#[tokio::test]
async fn office_extractor_emits_text_and_structure_artifacts() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    <w:p><w:r><w:t>Contact cpf 987.654.321-00</w:t></w:r></w:p>
  </w:body>
</w:document>"#;
    let content = build_docx(xml);
    let storage: Arc<dyn StorageService> = Arc::new(MemoryStorage::new());
    let storage_key = "blobs/office-test";
    storage.store(storage_key, &content).await.unwrap();

    let extractor = OfficeExtractor::new(Arc::clone(&storage), OfficeExtractorConfig::default());
    let evidence = docx_evidence(storage_key, &content);
    let pagination = Pagination::new("office:root", PaginationKind::None);
    let mut session = MockSession::new(pagination.clone(), evidence.clone(), 1024 * 1024);

    extractor
        .extract(&mut session, evidence, pagination)
        .await
        .unwrap();

    let result = session.into_result();
    assert_eq!(result.artifacts.len(), 1);
    let ArtifactValue::OfficeDocument { data } = &result.artifacts[0].value else {
        panic!("expected office document artifact");
    };
    assert_eq!(data.paragraphs.len(), 1);

    assert_eq!(result.evidences.len(), 1);
    let DerivedEvidenceContent::Inline { data } = &result.evidences[0].content else {
        panic!("expected inline derived evidence");
    };
    let text = std::str::from_utf8(data).unwrap();
    assert!(text.contains("987.654.321-00"));
}

#[tokio::test]
async fn office_extractor_skips_non_office() {
    let storage: Arc<dyn StorageService> = Arc::new(MemoryStorage::new());
    storage.store("blobs/plain", b"hello").await.unwrap();
    let extractor = OfficeExtractor::new(Arc::clone(&storage), OfficeExtractorConfig::default());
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

    let pagination = Pagination::new("office:root", PaginationKind::None);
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
