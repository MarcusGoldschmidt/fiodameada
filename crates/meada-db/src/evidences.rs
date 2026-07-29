use crate::query::{take_one, take_option, take_vec};
use crate::DB;
use anyhow::Context;
use meada_core::{build_evidence_search_text, CreateEvidenceInput, Evidence, ProcessingStatus};
use surrealdb::types::{object, RecordId};
use uuid::Uuid;

#[tracing::instrument(level = "debug", skip(db, input), fields(source_key = %input.source_key))]
pub async fn create_evidence(db: &DB, input: CreateEvidenceInput) -> anyhow::Result<Evidence> {
    let source = crate::sources::get_source(db, &input.source_id)
        .await?
        .context("source not found")?;
    if source.case_id != input.case_id {
        anyhow::bail!("source does not belong to case");
    }

    if let Some(parent_id) = input.parent_evidence_id.as_ref() {
        let parent = get_evidence(db, parent_id)
            .await?
            .context("parent evidence not found")?;
        if parent.case_id != input.case_id {
            anyhow::bail!("parent evidence does not belong to case");
        }
    }

    let root_evidence_id = resolve_root_evidence_id(db, &input).await?;

    let id = RecordId::new("evidence", Uuid::new_v4().to_string());
    let search_text = build_evidence_search_text(
        &input.source_key,
        &input.hash,
        &input.properties,
        input.body_text.as_deref(),
    );

    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                parent_evidence_id = $parent_evidence_id,
                root_evidence_id = $root_evidence_id,
                source_id = $source_id,
                source_key = $source_key,
                hash_md5 = $hash_md5,
                hash_sha1 = $hash_sha1,
                hash_sha256 = $hash_sha256,
                storage_key = $storage_key,
                storage_size = $storage_size,
                storage_content_type = $storage_content_type,
                local_path = $local_path,
                mime_type = $mime_type,
                size = $size,
                properties = $properties,
                search_text = $search_text,
                status = $status,
                collected_at = $collected_at,
                created_at = time::now(),
                updated_at = time::now()",
        )
        .bind(object! {
            id: id.clone(),
            case_id: input.case_id,
            parent_evidence_id: input.parent_evidence_id,
            root_evidence_id: root_evidence_id,
            source_id: input.source_id,
            source_key: input.source_key,
            hash_md5: input.hash.md5,
            hash_sha1: input.hash.sha1,
            hash_sha256: input.hash.sha256,
            storage_key: input.storage.as_ref().map(|s| s.key.clone()),
            storage_size: input.storage.as_ref().map(|s| s.size as i64),
            storage_content_type: input.storage.as_ref().and_then(|s| s.content_type.clone()),
            local_path: input.local_path,
            mime_type: input.mime_type,
            size: input.size as i64,
            properties: input.properties,
            search_text: search_text,
            status: ProcessingStatus::Stored,
            collected_at: input.collected_at,
        })
        .await
        .context("failed to create evidence")?;

    take_one(&mut response, "evidence creation returned no record")
}

#[tracing::instrument(skip(db), fields(evidence_id = ?id))]
pub async fn get_evidence(db: &DB, id: &RecordId) -> anyhow::Result<Option<Evidence>> {
    let mut response = db
        .query("SELECT * FROM $id")
        .bind(object! { id: id.clone() })
        .await
        .context("failed to fetch evidence")?;

    take_option(&mut response)
}

#[tracing::instrument(level = "debug", skip(db), fields(source_key = %source_key))]
pub async fn get_evidence_by_source_key(
    db: &DB,
    case_id: &RecordId,
    source_id: &RecordId,
    source_key: &str,
) -> anyhow::Result<Option<Evidence>> {
    let mut response = db
        .query(
            "SELECT * FROM evidence
             WHERE case_id = $case_id AND source_id = $source_id AND source_key = $source_key
             LIMIT 1",
        )
        .bind(object! {
            case_id: case_id.clone(),
            source_id: source_id.clone(),
            source_key: source_key,
        })
        .await
        .context("failed to fetch evidence by source key")?;

    let rows = take_vec(&mut response)?;
    Ok(rows.into_iter().next())
}

#[tracing::instrument(skip(db), fields(case_id = ?case_id))]
pub async fn list_evidences_by_case(db: &DB, case_id: &RecordId) -> anyhow::Result<Vec<Evidence>> {
    let mut response = db
        .query(
            "SELECT * FROM evidence
             WHERE case_id = $case_id
             ORDER BY source_key ASC",
        )
        .bind(object! { case_id: case_id.clone() })
        .await
        .context("failed to list evidences by case")?;

    take_vec(&mut response)
}

#[tracing::instrument(skip(db), fields(source_id = ?source_id))]
pub async fn list_evidences_by_source(
    db: &DB,
    source_id: &RecordId,
) -> anyhow::Result<Vec<Evidence>> {
    let mut response = db
        .query(
            "SELECT * FROM evidence
             WHERE source_id = $source_id
             ORDER BY source_key ASC",
        )
        .bind(object! { source_id: source_id.clone() })
        .await
        .context("failed to list evidences by source")?;

    take_vec(&mut response)
}

#[tracing::instrument(skip(db), fields(parent_id = ?parent_id))]
pub async fn list_evidences_by_parent(
    db: &DB,
    parent_id: &RecordId,
) -> anyhow::Result<Vec<Evidence>> {
    let mut response = db
        .query(
            "SELECT * FROM evidence
             WHERE parent_evidence_id = $parent_id
             ORDER BY source_key ASC",
        )
        .bind(object! { parent_id: parent_id.clone() })
        .await
        .context("failed to list evidences by parent")?;

    take_vec(&mut response)
}

#[tracing::instrument(skip(db), fields(root_id = ?root_id))]
pub async fn list_evidences_by_root(
    db: &DB,
    root_id: &RecordId,
) -> anyhow::Result<Vec<Evidence>> {
    let mut response = db
        .query(
            "SELECT * FROM evidence
             WHERE root_evidence_id = $root_id OR id = $root_id
             ORDER BY source_key ASC",
        )
        .bind(object! { root_id: root_id.clone() })
        .await
        .context("failed to list evidences by root")?;

    take_vec(&mut response)
}

#[tracing::instrument(skip(db), fields(source_id = ?source_id))]
pub async fn list_root_evidences_by_source(
    db: &DB,
    source_id: &RecordId,
) -> anyhow::Result<Vec<Evidence>> {
    let mut response = db
        .query(
            "SELECT * FROM evidence
             WHERE source_id = $source_id AND parent_evidence_id IS NONE
             ORDER BY source_key ASC",
        )
        .bind(object! { source_id: source_id.clone() })
        .await
        .context("failed to list root evidences by source")?;

    take_vec(&mut response)
}

pub struct EvidencePage {
    pub items: Vec<Evidence>,
    pub total: u64,
}

#[tracing::instrument(skip(db), fields(source_id = ?source_id))]
pub async fn count_root_evidences_by_source(
    db: &DB,
    source_id: &RecordId,
) -> anyhow::Result<u64> {
    let mut response = db
        .query(
            "SELECT count() AS total FROM evidence
             WHERE source_id = $source_id AND parent_evidence_id IS NONE
             GROUP ALL",
        )
        .bind(object! { source_id: source_id.clone() })
        .await
        .context("failed to count root evidences by source")?;

    let total: Option<i64> = response.take((0, "total"))?;
    Ok(total.unwrap_or(0).max(0) as u64)
}

#[tracing::instrument(skip(db), fields(source_id = ?source_id, limit, offset))]
pub async fn list_root_evidences_by_source_paged(
    db: &DB,
    source_id: &RecordId,
    limit: u32,
    offset: u32,
) -> anyhow::Result<EvidencePage> {
    let total = count_root_evidences_by_source(db, source_id).await?;

    let mut response = db
        .query(
            "SELECT * FROM evidence
             WHERE source_id = $source_id AND parent_evidence_id IS NONE
             ORDER BY source_key ASC
             LIMIT $limit START $offset",
        )
        .bind(object! {
            source_id: source_id.clone(),
            limit: limit,
            offset: offset,
        })
        .await
        .context("failed to list root evidences by source (paged)")?;

    let items = take_vec(&mut response)?;
    Ok(EvidencePage { items, total })
}

#[tracing::instrument(skip(db), fields(evidence_id = ?id))]
pub async fn update_evidence_status(
    db: &DB,
    id: &RecordId,
    status: ProcessingStatus,
) -> anyhow::Result<Evidence> {
    let mut response = db
        .query(
            "UPDATE $id SET
                status = $status,
                updated_at = time::now()
            RETURN AFTER",
        )
        .bind(object! {
            id: id.clone(),
            status: status,
        })
        .await
        .context("failed to update evidence status")?;

    take_one(&mut response, "evidence status update returned no record")
}

async fn resolve_root_evidence_id(
    db: &DB,
    input: &CreateEvidenceInput,
) -> anyhow::Result<Option<RecordId>> {
    let Some(parent_id) = input.parent_evidence_id.as_ref() else {
        return Ok(None);
    };

    let parent = get_evidence(db, parent_id)
        .await?
        .context("parent evidence not found")?;

    let root = if parent.parent_evidence_id.is_none() {
        parent_id.clone()
    } else {
        parent
            .root_evidence_id
            .clone()
            .context("parent derived evidence missing root_evidence_id")?
    };

    let root_evidence = get_evidence(db, &root)
        .await?
        .context("root evidence not found")?;
    if root_evidence.case_id != input.case_id {
        anyhow::bail!("root evidence does not belong to case");
    }

    Ok(Some(root))
}
