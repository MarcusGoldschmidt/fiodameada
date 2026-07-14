use meada_core::{RetrievedChunkHit, RetrieveFilters, RetrieveMode, RetrieveRequest, RetrieveResponse};

use crate::util::record_id_key;

pub fn fuse_hybrid(
    keyword: Vec<RetrievedChunkHit>,
    semantic: Vec<RetrievedChunkHit>,
    bm25_weight: f64,
    vector_weight: f64,
    top_k: u32,
) -> Vec<RetrievedChunkHit> {
    let k = 60.0;
    let mut scores: std::collections::HashMap<String, (RetrievedChunkHit, f64)> =
        std::collections::HashMap::new();

    for (rank, hit) in keyword.into_iter().enumerate() {
        let key = record_id_key(&hit.chunk.id);
        let rrf = bm25_weight / (k + rank as f64 + 1.0);
        scores
            .entry(key)
            .and_modify(|(_, score)| *score += rrf)
            .or_insert((hit, rrf));
    }

    for (rank, hit) in semantic.into_iter().enumerate() {
        let key = record_id_key(&hit.chunk.id);
        let rrf = vector_weight / (k + rank as f64 + 1.0);
        scores
            .entry(key)
            .and_modify(|(_, score)| *score += rrf)
            .or_insert((hit, rrf));
    }

    let mut fused: Vec<RetrievedChunkHit> = scores
        .into_values()
        .map(|(mut hit, score)| {
            hit.score = score;
            hit
        })
        .collect();
    fused.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    fused.truncate(top_k as usize);
    fused
}

pub async fn retrieve_keyword(
    db: &meada_db::DB,
    case_id: &surrealdb::types::RecordId,
    query: &str,
    top_k: u32,
    filters: &RetrieveFilters,
) -> anyhow::Result<Vec<RetrievedChunkHit>> {
    meada_db::retrieve::search_chunks_keyword(db, case_id, query, top_k, filters).await
}

pub async fn retrieve_semantic(
    db: &meada_db::DB,
    case_id: &surrealdb::types::RecordId,
    query_embedding: &[f32],
    top_k: u32,
    filters: &RetrieveFilters,
) -> anyhow::Result<Vec<RetrievedChunkHit>> {
    meada_db::retrieve::search_chunks_semantic(db, case_id, query_embedding, top_k, filters).await
}

pub async fn retrieve(
    db: &meada_db::DB,
    case_id: &surrealdb::types::RecordId,
    request: &RetrieveRequest,
    query_embedding: Option<&[f32]>,
    bm25_weight: f64,
    vector_weight: f64,
) -> anyhow::Result<RetrieveResponse> {
    let hits = match request.mode {
        RetrieveMode::Keyword => {
            retrieve_keyword(db, case_id, &request.query, request.top_k, &request.filters).await?
        }
        RetrieveMode::Semantic => {
            let embedding = query_embedding.ok_or_else(|| {
                anyhow::anyhow!("semantic retrieve requires query embedding")
            })?;
            retrieve_semantic(
                db,
                case_id,
                embedding,
                request.top_k,
                &request.filters,
            )
            .await?
        }
        RetrieveMode::Hybrid | RetrieveMode::HybridGraph | RetrieveMode::GlobalGraph => {
            let keyword =
                retrieve_keyword(db, case_id, &request.query, request.top_k, &request.filters)
                    .await?;
            let semantic = if let Some(embedding) = query_embedding {
                retrieve_semantic(
                    db,
                    case_id,
                    embedding,
                    request.top_k,
                    &request.filters,
                )
                .await?
            } else {
                Vec::new()
            };
            fuse_hybrid(
                keyword,
                semantic,
                bm25_weight,
                vector_weight,
                request.top_k,
            )
        }
    };

    Ok(RetrieveResponse::chunks_only(hits))
}

pub mod ask;

pub use ask::{
    build_ask_response, build_ask_response_with_blocks, build_ask_response_with_history,
    to_answer_view,
};
