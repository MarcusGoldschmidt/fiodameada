use meada_core::{FatalReason, IndexEmbeddingsPayloadValue, RuntimeError};
use meada_db::{evidence_convert, evidences};
use meada_extractor::DerivedEvidence;

use crate::context::WorkerContext;
use crate::record_id_to_string;
use crate::registry::effective_mime;
use crate::service::dispatch_evidence::enqueue_dispatch_evidence;
use crate::service::evidence_body_text::body_text_from_derived;
use crate::service::index_embeddings::{enqueue_index_embeddings, should_index_evidence_mime};
use crate::service::item_content::ingest_derived_evidence_content;
use crate::service::items::map_io_error;

#[tracing::instrument(skip(ctx, derived), fields(items_count = derived.len()))]
pub async fn persist_derived_evidences(
    ctx: &WorkerContext,
    parent: &meada_core::Evidence,
    derived: &[DerivedEvidence],
) -> Result<u64, RuntimeError> {
    if derived.is_empty() {
        return Ok(0);
    }

    let case_id = parent.case_id.clone();
    let source_id = parent.source_id.clone();
    let parent_evidence_id = parent.id.clone();
    let mut bytes_collected = 0u64;

    for item in derived {
        if item.size == 0 {
            let input = meada_core::CreateEvidenceInput {
                case_id: case_id.clone(),
                parent_evidence_id: Some(parent_evidence_id.clone()),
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

            if evidences::get_evidence_by_source_key(
                &ctx.db,
                &case_id,
                &source_id,
                &item.source_key,
            )
            .await
            .map_err(RuntimeError::from)?
            .is_none()
            {
                let evidence = evidences::create_evidence(&ctx.db, input)
                    .await
                    .map_err(RuntimeError::from)?;
                enqueue_dispatch_evidence(ctx, &case_id, &evidence.id, Some(&parent_evidence_id))
                    .await?;
            }

            continue;
        }

        if evidences::get_evidence_by_source_key(&ctx.db, &case_id, &source_id, &item.source_key)
            .await
            .map_err(RuntimeError::from)?
            .is_some()
        {
            continue;
        }

        let digest = ingest_derived_evidence_content(item, ctx.storage.as_ref())
            .await
            .map_err(|err| map_io_error("ingest derived evidence content", err))?;
        bytes_collected += item.size;

        let storage_key = format!("blobs/{}", digest.hash.sha256);

        let mut input = evidence_convert::derived_to_create_evidence_input(
            case_id.clone(),
            source_id.clone(),
            parent_evidence_id.clone(),
            item,
            digest.hash,
            Some(storage_key),
        );
        let mime_type = effective_mime(
            Some(&digest.sniff_prefix),
            item.id.rsplit_once('.').map(|(_, ext)| ext),
            item.content_type.as_deref(),
        );
        input.mime_type = mime_type.clone();
        if let Some(storage) = input.storage.as_mut() {
            storage.content_type = mime_type.clone();
        }
        input.body_text = body_text_from_derived(item, mime_type.as_deref());

        let evidence = evidences::create_evidence(&ctx.db, input)
            .await
            .map_err(RuntimeError::from)?;

        if evidence.parent_evidence_id.as_ref() != Some(&parent_evidence_id) {
            return Err(RuntimeError::Fatal(FatalReason::InvalidConfig {
                field: "parent_evidence_id".to_string(),
                message: "derived evidence missing parent_evidence_id".to_string(),
            }));
        }

        enqueue_dispatch_evidence(ctx, &case_id, &evidence.id, Some(&parent_evidence_id)).await?;
        if should_index_evidence_mime(evidence.mime_type.as_deref()) {
            enqueue_index_embeddings(
                ctx,
                &case_id,
                IndexEmbeddingsPayloadValue::Evidence {
                    case_id: record_id_to_string(&case_id),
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
    use meada_bus::Message;
    use meada_core::{
        ContentHash, CreateCaseInput, CreateEvidenceInput, CreateSourceInput, SourceConfig,
    };
    use meada_db::{DbConfig, cases, connect, evidences, sources};
    use meada_extractor::{DerivedEvidence, DerivedEvidenceContent};
    use meada_storage::{MemoryStorage, StorageService};

    use super::*;
    use crate::context::WorkerConfig;
    use crate::messages::DispatchEvidenceMessage;
    use crate::util::record_id_to_string;

    fn build_pdf_bytes() -> Vec<u8> {
        let mut pdf = String::from("%PDF-1.4\n");
        pdf.push_str("1 0 obj\n<< /Type /Catalog >>\nendobj\n");
        pdf.push_str("trailer\n<< /Size 2 >>\n%%EOF\n");
        pdf.into_bytes()
    }

    #[tokio::test]
    async fn persists_derived_evidence_with_parent_and_dispatches() {
        let db = Arc::new(connect(&DbConfig::memory()).await.unwrap());
        let storage = Arc::new(MemoryStorage::new());
        let ctx = WorkerContext::new(db.clone(), storage.clone(), WorkerConfig::default());

        let case = cases::create_case(
            &db,
            CreateCaseInput {
                name: "derived-test".to_string(),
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

        let parent = evidences::create_evidence(
            &db,
            CreateEvidenceInput {
                case_id: case.id.clone(),
                parent_evidence_id: None,
                source_id: source.id.clone(),
                source_key: "archive.zip".to_string(),
                hash: ContentHash::from_bytes(b"parent"),
                storage: Some(meada_core::StorageRef {
                    key: "blobs/parent".to_string(),
                    size: 6,
                    content_type: Some("application/zip".to_string()),
                }),
                mime_type: Some("application/zip".to_string()),
                local_path: None,
                size: 6,
                properties: serde_json::json!({}),
                collected_at: Utc::now(),
                body_text: None,
            },
        )
        .await
        .unwrap();

        let pdf_bytes = build_pdf_bytes();
        let derived = DerivedEvidence {
            id: "inner.pdf".to_string(),
            source_key: format!("{}::inner.pdf", parent.source_key),
            content_type: Some("application/pdf".to_string()),
            size: pdf_bytes.len() as u64,
            content: DerivedEvidenceContent::Inline {
                data: Bytes::from(pdf_bytes.clone()),
            },
            properties: serde_json::json!({ "kind": "embedded" }),
            collected_at: Utc::now(),
        };

        let bytes_collected =
            persist_derived_evidences(&ctx, &parent, std::slice::from_ref(&derived))
                .await
                .unwrap();

        assert_eq!(bytes_collected, pdf_bytes.len() as u64);

        let child = evidences::get_evidence_by_source_key(
            &db,
            &case.id,
            &source.id,
            "archive.zip::inner.pdf",
        )
        .await
        .unwrap()
        .expect("child evidence");

        assert_eq!(child.parent_evidence_id, Some(parent.id.clone()));
        assert_eq!(child.mime_type.as_deref(), Some("application/pdf"));
        assert!(child.storage_key.as_ref().unwrap().starts_with("blobs/"));
        assert!(
            storage
                .exists(child.storage_key.as_ref().unwrap())
                .await
                .unwrap()
        );

        let mut response = db
            .query("SELECT * FROM job WHERE topic = $topic")
            .bind(surrealdb::types::object! {
                topic: DispatchEvidenceMessage::topic(),
            })
            .await
            .unwrap();
        let dispatch_jobs: Vec<meada_core::Job> = response.take(0).unwrap();
        let child_id = record_id_to_string(&child.id);
        assert!(
            dispatch_jobs.iter().any(|job| {
                job.payload.get("evidence_id").and_then(|v| v.as_str()) == Some(child_id.as_str())
            }),
            "expected dispatch_evidence job for child evidence"
        );
    }
}
