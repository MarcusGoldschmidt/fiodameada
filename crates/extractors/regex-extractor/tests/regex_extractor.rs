use std::sync::Arc;

use meada_extractor::{
    ArtifactValue, EvidenceInput, Extractor, ExtractorError, Pagination, PaginationKind, SkipReason,
};
use meada_extractor::testing::MockSession;
use meada_storage::{MemoryStorage, StorageService};
use regex_extractor::{Config as RegexExtractorConfig, CustomRegexGroup, RegexExtractor};
use serde_json::json;

async fn text_evidence(bytes: &[u8]) -> (EvidenceInput, Arc<MemoryStorage>) {
    let storage = Arc::new(MemoryStorage::new());
    let key = "blobs/test";
    storage.store(key, bytes).await.unwrap();

    let input = EvidenceInput {
        evidence_id: "evidence:1".to_string(),
        source_key: "notes.txt".to_string(),
        storage_key: Some(key.to_string()),
        storage_size: Some(bytes.len() as u64),
        storage_content_type: Some("text/plain".to_string()),
        local_path: None,
        mime_type: Some("text/plain".to_string()),
        size: bytes.len() as u64,
        properties: json!({}),
    };

    (input, storage)
}

#[tokio::test]
async fn skips_non_readable_mime() {
    let storage = Arc::new(MemoryStorage::new());
    let input = EvidenceInput {
        evidence_id: "evidence:1".to_string(),
        source_key: "photo.jpg".to_string(),
        storage_key: None,
        storage_size: Some(0),
        storage_content_type: Some("image/jpeg".to_string()),
        local_path: None,
        mime_type: Some("image/jpeg".to_string()),
        size: 0,
        properties: json!({}),
    };

    let extractor = RegexExtractor::new(storage, RegexExtractorConfig::default());
    let mut session = MockSession::new(
        Pagination::new("regex:root", PaginationKind::None),
        input.clone(),
        1024,
    );

    let err = extractor
        .extract(&mut session, input, Pagination::new("regex:root", PaginationKind::None))
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        ExtractorError::Skipped(SkipReason::NotApplicable { .. })
    ));
}

#[tokio::test]
async fn finds_cpf_and_email_matches() {
    let content = b"contato: joao@example.com cpf 123.456.789-09";
    let (input, storage) = text_evidence(content).await;
    let extractor = RegexExtractor::new(storage, RegexExtractorConfig::default());
    let mut session = MockSession::new(
        Pagination::new("regex:root", PaginationKind::None),
        input.clone(),
        1024,
    );

    extractor
        .extract(&mut session, input, Pagination::new("regex:root", PaginationKind::None))
        .await
        .expect("regex extraction");

    let artifacts = session.artifacts();
    assert!(!artifacts.is_empty());

    let cpf = artifacts
        .iter()
        .find(|artifact| artifact.artifact_group.as_str() == "CPF")
        .expect("cpf artifact");

    let ArtifactValue::RegexMatches { data } = &cpf.value else {
        panic!("expected regex artifact");
    };
    assert_eq!(data.matches.len(), 1);
    assert_eq!(data.matches[0].raw, "123.456.789-09");
    assert_eq!(data.matches[0].normalized.as_deref(), Some("12345678909"));
}

#[tokio::test]
async fn finds_cep_match() {
    let content = b"endereco cep 01310-100";
    let (input, storage) = text_evidence(content).await;
    let extractor = RegexExtractor::new(storage, RegexExtractorConfig::default());
    let mut session = MockSession::new(
        Pagination::new("regex:root", PaginationKind::None),
        input.clone(),
        1024,
    );

    extractor
        .extract(&mut session, input, Pagination::new("regex:root", PaginationKind::None))
        .await
        .expect("regex extraction");

    let cep = session
        .artifacts()
        .iter()
        .find(|artifact| artifact.artifact_group.as_str() == "CEP")
        .expect("cep artifact");

    let ArtifactValue::RegexMatches { data } = &cep.value else {
        panic!("expected regex artifact");
    };
    assert_eq!(data.matches.len(), 1);
    assert_eq!(data.matches[0].raw, "01310-100");
    assert_eq!(data.matches[0].normalized.as_deref(), Some("01310100"));
}

#[tokio::test]
async fn supports_custom_group_from_config() {
    let content = b"invoice INV-123456";
    let (input, storage) = text_evidence(content).await;
    let config = RegexExtractorConfig {
        custom_groups: vec![CustomRegexGroup {
            id: "invoice".to_string(),
            group: "INVOICE".to_string(),
            pattern: r"INV-\d{6}".to_string(),
            post_process: None,
        }],
        ..Default::default()
    };
    let extractor = RegexExtractor::new(storage, config);
    let mut session = MockSession::new(
        Pagination::new("regex:root", PaginationKind::None),
        input.clone(),
        1024,
    );

    extractor
        .extract(&mut session, input, Pagination::new("regex:root", PaginationKind::None))
        .await
        .expect("regex extraction");

    let invoice = session
        .artifacts()
        .iter()
        .find(|artifact| artifact.artifact_group.as_str() == "INVOICE")
        .expect("invoice artifact");

    let ArtifactValue::RegexMatches { data } = &invoice.value else {
        panic!("expected regex artifact");
    };
    assert_eq!(data.matches[0].raw, "INV-123456");
}
