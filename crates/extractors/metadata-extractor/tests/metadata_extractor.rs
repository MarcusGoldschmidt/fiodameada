use std::sync::Arc;

use meada_extractor::testing::MockSession;
use meada_extractor::{
    ArtifactContent, ArtifactGroup, ArtifactValue, EvidenceInput, Extractor, ExtractorSession,
    Pagination, PaginationKind,
};
use meada_storage::{MemoryStorage, StorageService};
use metadata_extractor::MetadataExtractor;

fn build_test_pdf(title: &str, author: &str) -> Vec<u8> {
    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = vec![0usize];

    let objects = [
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n",
        "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n",
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>\nendobj\n",
        &format!("4 0 obj\n<< /Title ({title}) /Author ({author}) >>\nendobj\n"),
    ];

    for object in &objects {
        offsets.push(pdf.len());
        pdf.push_str(object);
    }

    let xref_start = pdf.len();
    pdf.push_str("xref\n");
    pdf.push_str(&format!("0 {}\n", offsets.len()));
    pdf.push_str("0000000000 65535 f \n");
    for offset in &offsets[1..] {
        pdf.push_str(&format!("{offset:010} 00000 n \n"));
    }
    pdf.push_str("trailer\n");
    pdf.push_str(&format!(
        "<< /Size {} /Root 1 0 R /Info 4 0 R >>\n",
        offsets.len()
    ));
    pdf.push_str("startxref\n");
    pdf.push_str(&format!("{xref_start}\n"));
    pdf.push_str("%%EOF\n");

    pdf.into_bytes()
}

fn evidence(storage_key: Option<&str>, mime_type: Option<&str>) -> EvidenceInput {
    EvidenceInput {
        evidence_id: "ev-1".to_string(),
        source_key: "docs/report.pdf".to_string(),
        mime_type: mime_type.map(str::to_string),
        size: 1024,
        properties: serde_json::json!({}),
        storage_key: storage_key.map(str::to_string),
        storage_size: Some(1024),
        storage_content_type: mime_type.map(str::to_string),
        local_path: None,
    }
}

fn pagination_none() -> Pagination {
    Pagination::new("metadata:1", PaginationKind::None)
}

async fn setup_storage(pdf_bytes: &[u8]) -> Arc<MemoryStorage> {
    let storage = Arc::new(MemoryStorage::new());
    storage.store("blobs/test-pdf", pdf_bytes).await.unwrap();
    storage
}

async fn run_extractor(
    storage: Arc<MemoryStorage>,
    evidence: EvidenceInput,
    pagination: Pagination,
) -> MockSession {
    let mut session = MockSession::new(pagination.clone(), evidence.clone(), u64::MAX);
    let extractor = MetadataExtractor::new(storage);
    extractor
        .extract(&mut session, evidence, pagination)
        .await
        .unwrap();
    session
}

#[tokio::test]
async fn extracts_pdf_metadata() {
    let pdf = build_test_pdf("Test Document", "Test Author");
    let storage = setup_storage(&pdf).await;
    let session = run_extractor(
        storage,
        evidence(Some("blobs/test-pdf"), Some("application/pdf")),
        pagination_none(),
    )
    .await;

    let result = session.into_result();
    assert_eq!(result.artifacts.len(), 1);
    assert_eq!(result.pages.len(), 0);

    let artifact = &result.artifacts[0];
    assert_eq!(artifact.id, "ev-1:metadata");
    assert_eq!(artifact.artifact_key, "metadata:full");
    assert_eq!(artifact.artifact_group, ArtifactGroup::new("METADATA"));
    assert!(matches!(artifact.content, ArtifactContent::Json));

    let ArtifactValue::Metadata { data } = &artifact.value else {
        panic!("Expected metadata artifact value");
    };
    let title = data.tags.get("Title").expect("Title tag");
    assert_eq!(title.value, "Test Document");
    assert_eq!(title.group, "PDF");
    let author = data.tags.get("Author").expect("Author tag");
    assert_eq!(author.value, "Test Author");
    assert_eq!(author.group, "PDF");
}

#[tokio::test]
async fn extracts_pdf_despite_wrong_mime() {
    let pdf = build_test_pdf("Title", "Author");
    let storage = setup_storage(&pdf).await;
    let session = run_extractor(
        storage,
        evidence(Some("blobs/test-pdf"), Some("image/png")),
        pagination_none(),
    )
    .await;

    let result = session.into_result();
    assert_eq!(result.artifacts.len(), 1);
}

#[tokio::test]
async fn fatal_without_storage_key() {
    let storage = Arc::new(MemoryStorage::new());
    let mut session = MockSession::new(
        pagination_none(),
        evidence(None, Some("application/pdf")),
        u64::MAX,
    );

    let extractor = MetadataExtractor::new(storage);
    let err = extractor
        .extract(
            &mut session,
            evidence(None, Some("application/pdf")),
            pagination_none(),
        )
        .await
        .unwrap_err();

    assert!(err.is_fatal());
}

#[tokio::test]
async fn skipped_unsupported_file_type() {
    let storage = setup_storage(b"not a pdf").await;
    let mut session = MockSession::new(
        pagination_none(),
        evidence(Some("blobs/test-pdf"), Some("application/pdf")),
        u64::MAX,
    );

    let extractor = MetadataExtractor::new(storage);
    let err = extractor
        .extract(
            &mut session,
            evidence(Some("blobs/test-pdf"), Some("application/pdf")),
            pagination_none(),
        )
        .await
        .unwrap_err();

    assert!(err.is_skipped());
}

#[tokio::test]
async fn fatal_unsupported_pagination() {
    let pdf = build_test_pdf("Title", "Author");
    let storage = setup_storage(&pdf).await;
    let pagination = Pagination::new(
        "metadata:1",
        PaginationKind::Page {
            page: 1,
            per_page: 1,
        },
    );
    let mut session = MockSession::new(
        pagination.clone(),
        evidence(Some("blobs/test-pdf"), Some("application/pdf")),
        u64::MAX,
    );

    let extractor = MetadataExtractor::new(storage);
    let err = extractor
        .extract(
            &mut session,
            evidence(Some("blobs/test-pdf"), Some("application/pdf")),
            pagination,
        )
        .await
        .unwrap_err();

    assert!(err.is_fatal());
}
