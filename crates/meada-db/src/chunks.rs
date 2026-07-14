use crate::DB;
use crate::query::{take_one, take_option, take_vec};
use anyhow::Context;
use meada_core::{Chunk, CreateChunkInput, UpsertChunksInput};
use surrealdb::types::{RecordId, object};
use uuid::Uuid;

fn artifact_filter_sql(artifact_id: Option<&RecordId>) -> &'static str {
    if artifact_id.is_some() {
        "AND artifact_id = $artifact_id"
    } else {
        "AND artifact_id IS NONE"
    }
}

#[tracing::instrument(skip(db, input))]
pub async fn upsert_chunks(db: &DB, input: UpsertChunksInput) -> anyhow::Result<Vec<Chunk>> {
    let mut upserted = Vec::with_capacity(input.chunks.len());

    for chunk in input.chunks {
        let record = upsert_one_chunk(
            db,
            &input.case_id,
            &input.evidence_id,
            input.artifact_id.as_ref(),
            chunk,
        )
        .await?;
        upserted.push(record);
    }

    Ok(upserted)
}

async fn upsert_one_chunk(
    db: &DB,
    case_id: &RecordId,
    evidence_id: &RecordId,
    artifact_id: Option<&RecordId>,
    chunk: CreateChunkInput,
) -> anyhow::Result<Chunk> {
    let search_text = chunk.search_text();
    let source_kind = chunk.source_kind.as_str().to_string();
    let artifact_filter = artifact_filter_sql(artifact_id);
    let find_sql = format!(
        "SELECT id FROM chunk
         WHERE case_id = $case_id
           AND evidence_id = $evidence_id
           {artifact_filter}
           AND chunk_index = $chunk_index
           AND content_hash = $content_hash
         LIMIT 1"
    );

    let mut find = db
        .query(&find_sql)
        .bind(object! {
            case_id: case_id.clone(),
            evidence_id: evidence_id.clone(),
            artifact_id: artifact_id.cloned(),
            chunk_index: chunk.chunk_index,
            content_hash: chunk.content_hash.clone(),
        })
        .await
        .context("failed to find existing chunk")?;

    let existing: Option<Chunk> = take_option(&mut find)?;

    if let Some(existing) = existing {
        let mut response = db
            .query(
                "UPDATE $id SET
                    text = $text,
                    span_start = $span_start,
                    span_end = $span_end,
                    source_kind = $source_kind,
                    embedding = $embedding,
                    embedding_model = $embedding_model,
                    search_text = $search_text,
                    updated_at = time::now()",
            )
            .bind(object! {
                id: existing.id.clone(),
                text: chunk.text,
                span_start: chunk.span_start,
                span_end: chunk.span_end,
                source_kind: source_kind,
                embedding: chunk.embedding,
                embedding_model: chunk.embedding_model,
                search_text: search_text,
            })
            .await
            .context("failed to update chunk")?;

        return take_one(&mut response, "chunk update returned no record");
    }

    let id = RecordId::new("chunk", Uuid::new_v4().to_string());
    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                evidence_id = $evidence_id,
                artifact_id = $artifact_id,
                chunk_index = $chunk_index,
                text = $text,
                span_start = $span_start,
                span_end = $span_end,
                source_kind = $source_kind,
                content_hash = $content_hash,
                embedding = $embedding,
                embedding_model = $embedding_model,
                search_text = $search_text,
                created_at = time::now(),
                updated_at = time::now()",
        )
        .bind(object! {
            id: id.clone(),
            case_id: case_id.clone(),
            evidence_id: evidence_id.clone(),
            artifact_id: artifact_id.cloned(),
            chunk_index: chunk.chunk_index,
            text: chunk.text,
            span_start: chunk.span_start,
            span_end: chunk.span_end,
            source_kind: source_kind,
            content_hash: chunk.content_hash,
            embedding: chunk.embedding,
            embedding_model: chunk.embedding_model,
            search_text: search_text,
        })
        .await
        .context("failed to create chunk")?;

    take_one(&mut response, "chunk creation returned no record")
}

#[tracing::instrument(skip(db, keep_hashes))]
pub async fn delete_stale_chunks(
    db: &DB,
    case_id: &RecordId,
    evidence_id: &RecordId,
    artifact_id: Option<&RecordId>,
    keep_hashes: &[String],
) -> anyhow::Result<u64> {
    let artifact_filter = artifact_filter_sql(artifact_id);
    let delete_sql = format!(
        "DELETE chunk
         WHERE case_id = $case_id
           AND evidence_id = $evidence_id
           {artifact_filter}
           AND content_hash NOT IN $keep_hashes"
    );

    let mut response = db
        .query(&delete_sql)
        .bind(object! {
            case_id: case_id.clone(),
            evidence_id: evidence_id.clone(),
            artifact_id: artifact_id.cloned(),
            keep_hashes: keep_hashes.to_vec(),
        })
        .await
        .context("failed to delete stale chunks")?;

    let deleted: Option<Vec<Chunk>> = response.take(0)?;
    Ok(deleted.map(|rows| rows.len() as u64).unwrap_or(0))
}

#[tracing::instrument(skip(db))]
pub async fn get_chunk(db: &DB, id: &RecordId) -> anyhow::Result<Option<Chunk>> {
    let mut response = db
        .query("SELECT * FROM $id")
        .bind(object! { id: id.clone() })
        .await
        .context("failed to fetch chunk")?;

    take_option(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn list_chunks_by_evidence(
    db: &DB,
    evidence_id: &RecordId,
) -> anyhow::Result<Vec<Chunk>> {
    let mut response = db
        .query(
            "SELECT * FROM chunk WHERE evidence_id = $evidence_id ORDER BY chunk_index ASC",
        )
        .bind(object! { evidence_id: evidence_id.clone() })
        .await
        .context("failed to list chunks by evidence")?;

    take_vec(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn list_chunks_by_case(
    db: &DB,
    case_id: &RecordId,
    limit: u32,
    offset: u32,
) -> anyhow::Result<Vec<Chunk>> {
    let mut response = db
        .query(
            "SELECT * FROM chunk WHERE case_id = $case_id ORDER BY created_at ASC LIMIT $limit START $offset",
        )
        .bind(object! {
            case_id: case_id.clone(),
            limit: limit,
            offset: offset,
        })
        .await
        .context("failed to list chunks by case")?;

    take_vec(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn list_chunks_needing_embedding(
    db: &DB,
    case_id: &RecordId,
    evidence_id: &RecordId,
    artifact_id: Option<&RecordId>,
) -> anyhow::Result<Vec<Chunk>> {
    let artifact_filter = artifact_filter_sql(artifact_id);
    let list_sql = format!(
        "SELECT * FROM chunk
         WHERE case_id = $case_id
           AND evidence_id = $evidence_id
           {artifact_filter}
           AND embedding = NONE
         ORDER BY chunk_index ASC"
    );

    let mut response = db
        .query(&list_sql)
        .bind(object! {
            case_id: case_id.clone(),
            evidence_id: evidence_id.clone(),
            artifact_id: artifact_id.cloned(),
        })
        .await
        .context("failed to list chunks needing embedding")?;

    take_vec(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn update_chunk_embedding(
    db: &DB,
    chunk_id: &RecordId,
    embedding: Vec<f32>,
    embedding_model: &str,
) -> anyhow::Result<Chunk> {
    let mut response = db
        .query(
            "UPDATE $id SET
                embedding = $embedding,
                embedding_model = $embedding_model,
                updated_at = time::now()",
        )
        .bind(object! {
            id: chunk_id.clone(),
            embedding: embedding,
            embedding_model: embedding_model.to_string(),
        })
        .await
        .context("failed to update chunk embedding")?;

    take_one(&mut response, "chunk embedding update returned no record")
}
