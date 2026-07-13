use std::io::Write;
use std::sync::Arc;

use archive_extractor::ArchiveExtractor;
use flate2::write::GzEncoder;
use flate2::Compression;
use meada_core::ArchiveExtractorConfig;
use meada_extractor::testing::MockSession;
use meada_extractor::{
    EvidenceInput, Extractor, ExtractorSession, Pagination, PaginationKind,
};
use meada_storage::{MemoryStorage, StorageService};
use tar::{Builder, Header};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

fn evidence_input(storage_key: &str, source_key: &str, mime: &str) -> EvidenceInput {
    EvidenceInput {
        evidence_id: "evidence:1".to_string(),
        source_key: source_key.to_string(),
        mime_type: Some(mime.to_string()),
        size: 0,
        properties: serde_json::json!({
            "extension": source_key.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("")
        }),
        storage_key: Some(storage_key.to_string()),
        storage_size: None,
        storage_content_type: Some(mime.to_string()),
        local_path: None,
    }
}

fn pagination() -> Pagination {
    Pagination::new("archive:1", PaginationKind::None)
}

async fn run_extractor(
    storage: Arc<dyn StorageService>,
    storage_key: &str,
    source_key: &str,
    mime: &str,
    bytes: &[u8],
) -> meada_extractor::ExtractResult {
    storage.store(storage_key, bytes).await.unwrap();

    let extractor = ArchiveExtractor::new(storage, ArchiveExtractorConfig::default());
    let evidence = evidence_input(storage_key, source_key, mime);
    let mut session = MockSession::new(pagination(), evidence.clone(), 1024 * 1024);

    extractor
        .extract(&mut session, evidence, pagination())
        .await
        .expect("archive extraction should succeed");

    session.into_result()
}

fn build_zip_with_files(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buffer = Vec::new();
    {
        let mut zip = ZipWriter::new(std::io::Cursor::new(&mut buffer));
        let options = SimpleFileOptions::default();
        for (name, content) in files {
            zip.start_file(*name, options).unwrap();
            zip.write_all(content).unwrap();
        }
        zip.finish().unwrap();
    }
    buffer
}

fn build_tar_gz_with_files(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut tar_bytes = Vec::new();
    {
        let mut builder = Builder::new(&mut tar_bytes);
        for (name, content) in files {
            let mut header = Header::new_gnu();
            header.set_size(content.len() as u64);
            header.set_cksum();
            builder.append_data(&mut header, *name, *content).unwrap();
        }
        builder.finish().unwrap();
    }

    let mut gz_bytes = Vec::new();
    {
        let mut encoder = GzEncoder::new(&mut gz_bytes, Compression::default());
        encoder.write_all(&tar_bytes).unwrap();
        encoder.finish().unwrap();
    }
    gz_bytes
}

fn build_gzip_single(content: &[u8]) -> Vec<u8> {
    let mut gz_bytes = Vec::new();
    {
        let mut encoder = GzEncoder::new(&mut gz_bytes, Compression::default());
        encoder.write_all(content).unwrap();
        encoder.finish().unwrap();
    }
    gz_bytes
}

#[tokio::test]
async fn extracts_zip_entries() {
    let storage = Arc::new(MemoryStorage::new());
    let zip_bytes = build_zip_with_files(&[
        ("readme.txt", b"hello zip"),
        ("docs/report.pdf", b"%PDF-1.4 zip pdf"),
    ]);

    let result = run_extractor(
        storage,
        "blobs/zip-test",
        "archive.zip",
        "application/zip",
        &zip_bytes,
    )
    .await;

    assert_eq!(result.evidences.len(), 2);
    assert!(result
        .evidences
        .iter()
        .any(|e| e.id == "readme.txt" && e.source_key == "archive.zip::readme.txt"));
    assert!(result
        .evidences
        .iter()
        .any(|e| e.id == "docs/report.pdf"));
}

#[tokio::test]
async fn extracts_tar_gz_entries() {
    let storage = Arc::new(MemoryStorage::new());
    let archive = build_tar_gz_with_files(&[("inner.txt", b"tar gz content")]);

    let result = run_extractor(
        storage,
        "blobs/tgz-test",
        "bundle.tar.gz",
        "application/gzip",
        &archive,
    )
    .await;

    assert_eq!(result.evidences.len(), 1);
    assert_eq!(result.evidences[0].id, "inner.txt");
}

#[tokio::test]
async fn extracts_single_gzip_file() {
    let storage = Arc::new(MemoryStorage::new());
    let archive = build_gzip_single(b"plain gzip payload");

    let result = run_extractor(
        storage,
        "blobs/gz-test",
        "payload.gz",
        "application/gzip",
        &archive,
    )
    .await;

    assert_eq!(result.evidences.len(), 1);
    assert_eq!(result.evidences[0].id, "payload");
}

#[tokio::test]
async fn rejects_parent_traversal_paths_in_zip() {
    let storage = Arc::new(MemoryStorage::new());
    let zip_bytes = build_zip_with_files(&[("../escape.txt", b"bad path"), ("safe.txt", b"ok")]);

    let result = run_extractor(
        storage,
        "blobs/zip-unsafe",
        "unsafe.zip",
        "application/zip",
        &zip_bytes,
    )
    .await;

    assert_eq!(result.evidences.len(), 1);
    assert_eq!(result.evidences[0].id, "safe.txt");
}

#[cfg(test)]
mod format_tests {
    use archive_extractor::format::{detect_format, sniff_format, Format};

    #[test]
    fn detect_zip_from_magic() {
        let format = detect_format(b"PK\x03\x04", None, None, "blob.bin").unwrap();
        assert_eq!(format, Format::Zip);
    }

    #[test]
    fn detect_tar_gz_from_extension() {
        let bytes = super::build_gzip_single(b"not checked deeply");
        let format = detect_format(&bytes, Some("tgz"), None, "archive.tgz").unwrap();
        assert_eq!(format, Format::TarGz);
    }

    #[test]
    fn sniff_7z_magic() {
        assert_eq!(
            sniff_format(b"7z\xbc\xaf\x27\x1c\x00"),
            Some(Format::SevenZ)
        );
    }
}
