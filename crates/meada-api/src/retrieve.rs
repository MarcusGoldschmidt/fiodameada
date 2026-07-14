use meada_core::{ChunkHitView, GraphContextHit, RagConfig, RetrieveRequest, RetrieveResponse, TextSpanView};
use meada_db::{cases, DB};
use meada_ai::resolve_embedding_provider;
use meada_worker::record_id_to_string;
use surrealdb::types::RecordId;

use crate::graph::retrieve_with_graph;

pub async fn retrieve_chunks(
    db: &DB,
    case_id: &RecordId,
    request: RetrieveRequest,
) -> anyhow::Result<RetrieveResponse> {
    let case = cases::get_case(db, case_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("case not found"))?;

    let rag_config = RagConfig::from_metadata(&case.metadata);
    if !rag_config.enabled {
        anyhow::bail!("rag is disabled for this case");
    }

    match request.mode {
        meada_core::RetrieveMode::HybridGraph | meada_core::RetrieveMode::GlobalGraph => {
            retrieve_with_graph(db, case_id, request).await
        }
        _ => {
            let embedder = resolve_embedding_provider(&rag_config.embedding);
            let query_embedding = embedder.embed_one(&request.query).await.ok();
            meada_ai::retrieve(
                db,
                case_id,
                &request,
                query_embedding.as_deref(),
                rag_config.retrieval.bm25_weight,
                rag_config.retrieval.vector_weight,
            )
            .await
        }
    }
}

pub fn to_chunk_hit_views(response: RetrieveResponse) -> Vec<ChunkHitView> {
    response
        .hits
        .into_iter()
        .map(|hit| ChunkHitView {
            score: hit.score,
            text: hit.chunk.text.clone(),
            chunk_id: record_id_to_string(&hit.chunk.id),
            evidence_id: record_id_to_string(&hit.chunk.evidence_id),
            artifact_id: hit
                .chunk
                .artifact_id
                .as_ref()
                .map(record_id_to_string),
            source_key: hit.source_key.unwrap_or_default(),
            span: TextSpanView {
                start: hit.chunk.span_start,
                end: hit.chunk.span_end,
                text: hit.chunk.text,
            },
        })
        .collect()
}

pub fn to_graph_context_views(response: &RetrieveResponse) -> Vec<GraphContextHit> {
    response.graph_context.clone()
}
