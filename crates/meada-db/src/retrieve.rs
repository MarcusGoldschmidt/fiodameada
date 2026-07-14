use crate::DB;
use crate::query::take_vec;
use anyhow::Context;
use meada_core::{Chunk, RetrievedChunkHit, RetrieveFilters};
use surrealdb::types::{RecordId, SurrealValue, ToSql, object};

fn filter_clause(filters: &RetrieveFilters) -> String {
    let mut clauses = Vec::new();
    if filters.evidence_id.is_some() {
        clauses.push("evidence_id = $evidence_id".to_string());
    }
    if filters.source_kind.is_some() {
        clauses.push("source_kind = $source_kind".to_string());
    }
    if filters.mime_type.is_some() {
        clauses.push(
            "evidence_id IN (SELECT id FROM evidence WHERE mime_type = $mime_type)".to_string(),
        );
    }
    if clauses.is_empty() {
        String::new()
    } else {
        format!(" AND {}", clauses.join(" AND "))
    }
}

async fn load_source_keys(
    db: &DB,
    chunks: &[Chunk],
) -> anyhow::Result<std::collections::HashMap<String, String>> {
    let mut evidence_ids: Vec<RecordId> = chunks
        .iter()
        .map(|chunk| chunk.evidence_id.clone())
        .collect();
    evidence_ids.sort_by_key(|id| id.to_sql());
    evidence_ids.dedup_by(|a, b| a.to_sql() == b.to_sql());

    let mut map = std::collections::HashMap::new();
    for evidence_id in evidence_ids {
        let mut response = db
            .query("SELECT source_key FROM $id")
            .bind(object! { id: evidence_id.clone() })
            .await?;
        let rows: Vec<serde_json::Value> = response.take(0)?;
        if let Some(row) = rows.into_iter().next() {
            if let Some(source_key) = row.get("source_key").and_then(|v| v.as_str()) {
                map.insert(evidence_id.to_sql(), source_key.to_string());
            }
        }
    }
    Ok(map)
}

fn to_hits(
    chunks: Vec<Chunk>,
    scores: Vec<f64>,
    source_keys: &std::collections::HashMap<String, String>,
) -> Vec<RetrievedChunkHit> {
    chunks
        .into_iter()
        .zip(scores)
        .map(|(chunk, score)| {
            let source_key = source_keys.get(&chunk.evidence_id.to_sql()).cloned();
            RetrievedChunkHit {
                score,
                chunk,
                source_key,
            }
        })
        .collect()
}

#[derive(Debug, SurrealValue)]
struct ScoredChunk {
    #[allow(dead_code)]
    id: RecordId,
    case_id: RecordId,
    evidence_id: RecordId,
    artifact_id: Option<RecordId>,
    chunk_index: u32,
    text: String,
    span_start: u32,
    span_end: u32,
    source_kind: String,
    content_hash: String,
    embedding: Option<Vec<f32>>,
    embedding_model: Option<String>,
    search_text: String,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
    score: f64,
}

impl ScoredChunk {
    fn into_chunk(self) -> Chunk {
        Chunk {
            id: self.id,
            case_id: self.case_id,
            evidence_id: self.evidence_id,
            artifact_id: self.artifact_id,
            chunk_index: self.chunk_index,
            text: self.text,
            span_start: self.span_start,
            span_end: self.span_end,
            source_kind: self.source_kind,
            content_hash: self.content_hash,
            embedding: self.embedding,
            embedding_model: self.embedding_model,
            search_text: self.search_text,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

#[tracing::instrument(skip(db))]
pub async fn search_chunks_keyword(
    db: &DB,
    case_id: &RecordId,
    query: &str,
    top_k: u32,
    filters: &RetrieveFilters,
) -> anyhow::Result<Vec<RetrievedChunkHit>> {
    let filter_sql = filter_clause(filters);
    let sql = format!(
        "SELECT *, search::score(0) AS score FROM chunk
         WHERE case_id = $case_id AND search_text @0@ $query{filter_sql}
         ORDER BY score DESC
         LIMIT $top_k"
    );

    let evidence_id = filters
        .evidence_id
        .as_ref()
        .and_then(|id| RecordId::parse_simple(id).ok());

    let mut response = db
        .query(&sql)
        .bind(object! {
            case_id: case_id.clone(),
            query: query.to_string(),
            top_k: top_k,
            evidence_id: evidence_id,
            source_kind: filters.source_kind.clone(),
            mime_type: filters.mime_type.clone(),
        })
        .await
        .context("failed keyword chunk search")?;

    let rows: Vec<ScoredChunk> = take_vec(&mut response)?;
    let scores: Vec<f64> = rows.iter().map(|row| row.score).collect();
    let chunks: Vec<Chunk> = rows.into_iter().map(ScoredChunk::into_chunk).collect();
    let source_keys = load_source_keys(db, &chunks).await?;
    Ok(to_hits(chunks, scores, &source_keys))
}

#[tracing::instrument(skip(db, query_embedding))]
pub async fn search_chunks_semantic(
    db: &DB,
    case_id: &RecordId,
    query_embedding: &[f32],
    top_k: u32,
    filters: &RetrieveFilters,
) -> anyhow::Result<Vec<RetrievedChunkHit>> {
    let filter_sql = filter_clause(filters);
    let sql = format!(
        "SELECT *, vector::distance::cosine(embedding, $query_embedding) AS score FROM chunk
         WHERE case_id = $case_id AND embedding != NONE{filter_sql}
         ORDER BY score ASC
         LIMIT $top_k"
    );

    let evidence_id = filters
        .evidence_id
        .as_ref()
        .and_then(|id| RecordId::parse_simple(id).ok());

    let mut response = db
        .query(&sql)
        .bind(object! {
            case_id: case_id.clone(),
            query_embedding: query_embedding.to_vec(),
            top_k: top_k,
            evidence_id: evidence_id,
            source_kind: filters.source_kind.clone(),
            mime_type: filters.mime_type.clone(),
        })
        .await
        .context("failed semantic chunk search")?;

    let rows: Vec<ScoredChunk> = take_vec(&mut response)?;
    let scores: Vec<f64> = rows
        .iter()
        .map(|row| 1.0 / (1.0 + row.score))
        .collect();
    let chunks: Vec<Chunk> = rows.into_iter().map(ScoredChunk::into_chunk).collect();
    let source_keys = load_source_keys(db, &chunks).await?;
    Ok(to_hits(chunks, scores, &source_keys))
}
