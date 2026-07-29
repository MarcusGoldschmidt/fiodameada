use meada_core::{IndexEmbeddingsPayloadValue, RetryableReason, RuntimeError};
use meada_db::{evidence_convert, evidences};
use meada_loader::Item;
use surrealdb::types::RecordId;

use crate::context::WorkerContext;
use crate::record_id_to_string;
use crate::registry::effective_mime;
use crate::service::dispatch_evidence::enqueue_dispatch_evidence;
use crate::service::evidence_body_text::body_text_from_item;
use crate::service::index_embeddings::{enqueue_index_embeddings, should_index_evidence_mime};
use crate::service::item_content::ingest_item_content;

pub(crate) fn map_io_error(context: &str, err: impl std::fmt::Display) -> RuntimeError {
    RuntimeError::Retryable(RetryableReason::TempIo {
        message: format!("{context}: {err}"),
    })
}

#[tracing::instrument(skip(ctx, items), fields(items_count = items.len()))]
pub async fn persist_items(
    ctx: &WorkerContext,
    case_id: &RecordId,
    source_id: &RecordId,
    items: &[Item],
) -> Result<u64, RuntimeError> {
    let mut bytes_collected = 0u64;

    for item in items {
        if item.size == 0 {
            let input = meada_core::CreateEvidenceInput {
                case_id: case_id.clone(),
                parent_evidence_id: None,
                source_id: source_id.clone(),
                source_key: item.source_key.clone(),
                hash: meada_core::ContentHash::from_bytes(&[]),
                storage: None,
                local_path: None,
                mime_type: item.content_type.clone(),
                size: 0,
                properties: item.properties.clone(),
                collected_at: item.collected_at,
                body_text: None,
            };

            if evidences::get_evidence_by_source_key(&ctx.db, case_id, source_id, &item.source_key)
                .await
                .map_err(RuntimeError::from)?
                .is_none()
            {
                let evidence = evidences::create_evidence(&ctx.db, input)
                    .await
                    .map_err(RuntimeError::from)?;
                enqueue_dispatch_evidence(
                    ctx,
                    case_id,
                    &evidence.id,
                    evidence.parent_evidence_id.as_ref(),
                )
                .await?;
            }

            continue;
        }

        if evidences::get_evidence_by_source_key(&ctx.db, case_id, source_id, &item.source_key)
            .await
            .map_err(RuntimeError::from)?
            .is_some()
        {
            continue;
        }

        let digest = ingest_item_content(item, ctx.storage.as_ref())
            .await
            .map_err(|err| map_io_error("ingest item content", err))?;
        bytes_collected += item.size;

        let mime_type = effective_mime(
            Some(&digest.sniff_prefix),
            item.properties.get("extension").and_then(|v| v.as_str()),
            item.content_type.as_deref(),
        );

        let mut input = match &item.content {
            meada_loader::ItemContent::Referenced { path } => {
                evidence_convert::item_to_create_evidence_input(
                    case_id.clone(),
                    source_id.clone(),
                    item,
                    digest.hash,
                    None,
                    Some(path.clone()),
                )
            }
            _ => {
                let storage_key = format!("blobs/{}", digest.hash.sha256);
                evidence_convert::item_to_create_evidence_input(
                    case_id.clone(),
                    source_id.clone(),
                    item,
                    digest.hash,
                    Some(storage_key),
                    None,
                )
            }
        };
        input.mime_type = mime_type.clone();
        if let Some(storage) = input.storage.as_mut() {
            storage.content_type = mime_type.clone();
        }
        input.body_text = body_text_from_item(item, mime_type.as_deref());

        let evidence = evidences::create_evidence(&ctx.db, input)
            .await
            .map_err(RuntimeError::from)?;
        enqueue_dispatch_evidence(
            ctx,
            case_id,
            &evidence.id,
            evidence.parent_evidence_id.as_ref(),
        )
        .await?;
        if should_index_evidence_mime(evidence.mime_type.as_deref()) {
            enqueue_index_embeddings(
                ctx,
                case_id,
                IndexEmbeddingsPayloadValue::Evidence {
                    case_id: record_id_to_string(case_id),
                    evidence_id: record_id_to_string(&evidence.id),
                },
            )
            .await?;
        }
    }

    Ok(bytes_collected)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use bytes::Bytes;
    use chrono::Utc;
    use meada_core::{CreateCaseInput, CreateSourceInput, SourceConfig};
    use meada_db::{DbConfig, cases, connect, evidences, sources};
    use meada_loader::{Item, ItemContent, ItemGroup};
    use meada_storage::{MemoryStorage, StorageService};
    use std::io::Write;
    use tempfile::NamedTempFile;
    use tokio::io::AsyncReadExt;

    use super::*;
    use crate::context::WorkerConfig;

    fn build_pdf_bytes(title: &str) -> Vec<u8> {
        let mut pdf = String::from("%PDF-1.4\n");
        pdf.push_str("1 0 obj\n<< /Type /Catalog >>\nendobj\n");
        pdf.push_str(&format!("2 0 obj\n<< /Title ({title}) >>\nendobj\n"));
        pdf.push_str("trailer\n<< /Size 3 >>\n%%EOF\n");
        pdf.into_bytes()
    }

    #[tokio::test]
    async fn streams_stored_temp_to_storage() {
        let db = Arc::new(connect(&DbConfig::memory()).await.unwrap());
        let storage = Arc::new(MemoryStorage::new());
        let ctx = WorkerContext::new(db.clone(), storage.clone(), WorkerConfig::default());

        let case = cases::create_case(
            &db,
            CreateCaseInput {
                name: "persist-test".to_string(),
                description: None,
                metadata: serde_json::json!({}),
            },
        )
        .await
        .unwrap();

        let source = sources::create_source(
            &db,
            CreateSourceInput {
                case_id: case.id.clone(),
                name: "folder".to_string(),
                config: SourceConfig::Folder {
                    path: "/tmp".to_string(),
                    copy_blobs: false,
                },
                enabled: true,
                schedule: None,
            },
        )
        .await
        .unwrap();

        let pdf_bytes = build_pdf_bytes("Streaming Test");
        let mut temp_file = NamedTempFile::new().unwrap();
        temp_file.write_all(&pdf_bytes).unwrap();
        let temp_path = temp_file.path().to_string_lossy().into_owned();

        let item = Item {
            id: "doc-1".to_string(),
            item_group: ItemGroup::new("FILES"),
            source_key: "doc-1.pdf".to_string(),
            content_type: Some("application/pdf".to_string()),
            size: pdf_bytes.len() as u64,
            content: ItemContent::StoredTemp { path: temp_path },
            properties: serde_json::json!({}),
            collected_at: Utc::now(),
        };

        let bytes_collected = persist_items(&ctx, &case.id, &source.id, &[item])
            .await
            .unwrap();

        assert_eq!(bytes_collected, pdf_bytes.len() as u64);

        let evidence =
            evidences::get_evidence_by_source_key(&db, &case.id, &source.id, "doc-1.pdf")
                .await
                .unwrap()
                .expect("evidence should exist");

        assert_eq!(evidence.mime_type.as_deref(), Some("application/pdf"));

        let storage_key = evidence.storage_key.expect("storage key");
        let mut reader = storage.get_reader(&storage_key).await.unwrap();
        let mut stored = Vec::new();
        reader.read_to_end(&mut stored).await.unwrap();
        assert_eq!(stored, pdf_bytes);
    }

    #[tokio::test]
    async fn deduplicates_blob_by_hash() {
        let db = Arc::new(connect(&DbConfig::memory()).await.unwrap());
        let storage = Arc::new(MemoryStorage::new());
        let ctx = WorkerContext::new(db.clone(), storage.clone(), WorkerConfig::default());

        let case = cases::create_case(
            &db,
            CreateCaseInput {
                name: "dedup-test".to_string(),
                description: None,
                metadata: serde_json::json!({}),
            },
        )
        .await
        .unwrap();

        let source = sources::create_source(
            &db,
            CreateSourceInput {
                case_id: case.id.clone(),
                name: "folder".to_string(),
                config: SourceConfig::Folder {
                    path: "/tmp".to_string(),
                    copy_blobs: false,
                },
                enabled: true,
                schedule: None,
            },
        )
        .await
        .unwrap();

        let data = Bytes::from_static(b"same-content");
        let make_item = |source_key: &str| Item {
            id: source_key.to_string(),
            item_group: ItemGroup::new("FILES"),
            source_key: source_key.to_string(),
            content_type: Some("text/plain".to_string()),
            size: data.len() as u64,
            content: ItemContent::Inline { data: data.clone() },
            properties: serde_json::json!({}),
            collected_at: Utc::now(),
        };

        persist_items(
            &ctx,
            &case.id,
            &source.id,
            &[make_item("a.txt"), make_item("b.txt")],
        )
        .await
        .unwrap();

        let keys = storage.list("blobs/").await.unwrap();
        assert_eq!(keys.len(), 1);
    }

    #[tokio::test]
    async fn indexes_text_body_in_search_text() {
        let db = Arc::new(connect(&DbConfig::memory()).await.unwrap());
        let storage = Arc::new(MemoryStorage::new());
        let ctx = WorkerContext::new(db.clone(), storage.clone(), WorkerConfig::default());

        let case = cases::create_case(
            &db,
            CreateCaseInput {
                name: "text-fts-test".to_string(),
                description: None,
                metadata: serde_json::json!({}),
            },
        )
        .await
        .unwrap();

        let source = sources::create_source(
            &db,
            CreateSourceInput {
                case_id: case.id.clone(),
                name: "folder".to_string(),
                config: SourceConfig::Folder {
                    path: "/tmp".to_string(),
                    copy_blobs: false,
                },
                enabled: true,
                schedule: None,
            },
        )
        .await
        .unwrap();

        let data = Bytes::from_static(b"confidential contract terms");
        let item = Item {
            id: "memo.txt".to_string(),
            item_group: ItemGroup::new("FILES"),
            source_key: "memo.txt".to_string(),
            content_type: Some("text/plain".to_string()),
            size: data.len() as u64,
            content: ItemContent::Inline { data },
            properties: serde_json::json!({}),
            collected_at: Utc::now(),
        };

        persist_items(&ctx, &case.id, &source.id, &[item])
            .await
            .unwrap();

        let evidence = evidences::get_evidence_by_source_key(&db, &case.id, &source.id, "memo.txt")
            .await
            .unwrap()
            .expect("evidence should exist");

        let search_text = evidence.search_text.expect("search_text should be set");
        assert!(search_text.contains("confidential contract terms"));
    }

    #[tokio::test]
    async fn referenced_content_persists_local_path_without_blob() {
        let db = Arc::new(connect(&DbConfig::memory()).await.unwrap());
        let storage = Arc::new(MemoryStorage::new());
        let ctx = WorkerContext::new(db.clone(), storage.clone(), WorkerConfig::default());

        let case = cases::create_case(
            &db,
            CreateCaseInput {
                name: "referenced-test".to_string(),
                description: None,
                metadata: serde_json::json!({}),
            },
        )
        .await
        .unwrap();

        let source = sources::create_source(
            &db,
            CreateSourceInput {
                case_id: case.id.clone(),
                name: "folder".to_string(),
                config: SourceConfig::folder("/tmp"),
                enabled: true,
                schedule: None,
            },
        )
        .await
        .unwrap();

        let pdf_bytes = build_pdf_bytes("Referenced Test");
        let mut temp_file = NamedTempFile::new().unwrap();
        temp_file.write_all(&pdf_bytes).unwrap();
        let temp_path = temp_file.path().to_string_lossy().into_owned();

        let item = Item {
            id: temp_path.clone(),
            item_group: ItemGroup::new("FILES"),
            source_key: temp_path.clone(),
            content_type: Some("application/pdf".to_string()),
            size: pdf_bytes.len() as u64,
            content: ItemContent::Referenced {
                path: temp_path.clone(),
            },
            properties: serde_json::json!({}),
            collected_at: Utc::now(),
        };

        let bytes_collected = persist_items(&ctx, &case.id, &source.id, &[item])
            .await
            .unwrap();

        assert_eq!(bytes_collected, pdf_bytes.len() as u64);

        let evidence = evidences::get_evidence_by_source_key(&db, &case.id, &source.id, &temp_path)
            .await
            .unwrap()
            .expect("evidence should exist");

        assert_eq!(evidence.mime_type.as_deref(), Some("application/pdf"));
        assert_eq!(evidence.local_path.as_deref(), Some(temp_path.as_str()));
        assert!(evidence.storage_key.is_none());
        assert!(storage.list("blobs/").await.unwrap().is_empty());
    }
}
