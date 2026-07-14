use meada_core::{
    GraphContextHit, GraphContextKind, GraphRetrievalConfig, RagConfig, Relation, RetrieveMode,
    RetrieveRequest, RetrieveResponse,
};
use meada_db::{DB, entities, graph_communities};
use meada_ai::{retrieve, retrieve_keyword};
use surrealdb::types::{RecordId, ToSql};

use crate::traversal::seed_entities_from_query;

pub async fn graph_retrieve(
    db: &DB,
    case_id: &RecordId,
    request: &RetrieveRequest,
    rag_config: &RagConfig,
    query_embedding: Option<&[f32]>,
) -> anyhow::Result<RetrieveResponse> {
    let chunk_mode = match request.mode {
        RetrieveMode::GlobalGraph => RetrieveMode::Hybrid,
        mode => mode,
    };

    let chunk_request = RetrieveRequest {
        query: request.query.clone(),
        mode: chunk_mode,
        top_k: request.top_k,
        filters: request.filters.clone(),
    };

    let mut response = retrieve(
        db,
        case_id,
        &chunk_request,
        query_embedding,
        rag_config.retrieval.bm25_weight,
        rag_config.retrieval.vector_weight,
    )
    .await?;

    if !rag_config.graph.enabled {
        return Ok(response);
    }

    let graph_cfg = &rag_config.graph.retrieval;
    let mut graph_context = match request.mode {
        RetrieveMode::HybridGraph => {
            build_graph_context(db, case_id, &request.query, graph_cfg).await?
        }
        RetrieveMode::GlobalGraph => {
            build_global_context(db, case_id, &request.query, query_embedding, graph_cfg).await?
        }
        _ => Vec::new(),
    };

    graph_context.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    response.graph_context = graph_context;
    Ok(response)
}

async fn build_graph_context(
    db: &DB,
    case_id: &RecordId,
    query: &str,
    config: &GraphRetrievalConfig,
) -> anyhow::Result<Vec<GraphContextHit>> {
    let seeds = seed_entities_from_query(db, case_id, query, 5).await?;
    let mut hits = Vec::new();

    for seed in seeds {
        let neighborhood =
            entities::neighbors(db, &seed, config.graph_hops).await?;
        let mut entity_set = neighborhood;
        entity_set.push(seed.clone());

        let relations = entities::list_relations_for_entity(db, &seed).await?;
        for relation in relations {
            if !entity_set.contains(&relation.from_id) && !entity_set.contains(&relation.to_id) {
                continue;
            }
            hits.push(relation_fact_hit(relation, config.graph_weight));
        }
    }

    Ok(hits)
}

async fn build_global_context(
    db: &DB,
    case_id: &RecordId,
    query: &str,
    query_embedding: Option<&[f32]>,
    config: &GraphRetrievalConfig,
) -> anyhow::Result<Vec<GraphContextHit>> {
    let keyword = graph_communities::search_communities_keyword(
        db,
        case_id,
        query,
        config.community_top_k,
    )
    .await?;

    let semantic = if let Some(embedding) = query_embedding {
        graph_communities::search_communities_semantic(
            db,
            case_id,
            embedding,
            config.community_top_k,
        )
        .await
        .unwrap_or_default()
    } else {
        Vec::new()
    };

    let mut by_id = std::collections::HashMap::new();
    for hit in keyword {
        by_id
            .entry(hit.community.id.to_sql())
            .and_modify(|existing: &mut GraphContextHit| {
                existing.score += hit.score * config.community_weight;
            })
            .or_insert(GraphContextHit {
                score: hit.score * config.community_weight,
                kind: GraphContextKind::Community,
                text: hit.community.summary.clone(),
                entity_ids: hit
                    .community
                    .entity_ids
                    .iter()
                    .map(|id| id.to_sql())
                    .collect(),
                relation_ids: hit
                    .community
                    .relation_ids
                    .iter()
                    .map(|id| id.to_sql())
                    .collect(),
                community_id: Some(hit.community.id.to_sql()),
            });
    }

    for hit in semantic {
        by_id
            .entry(hit.community.id.to_sql())
            .and_modify(|existing: &mut GraphContextHit| {
                existing.score += hit.score * config.community_weight;
            })
            .or_insert(GraphContextHit {
                score: hit.score * config.community_weight,
                kind: GraphContextKind::Community,
                text: hit.community.summary.clone(),
                entity_ids: hit
                    .community
                    .entity_ids
                    .iter()
                    .map(|id| id.to_sql())
                    .collect(),
                relation_ids: hit
                    .community
                    .relation_ids
                    .iter()
                    .map(|id| id.to_sql())
                    .collect(),
                community_id: Some(hit.community.id.to_sql()),
            });
    }

    Ok(by_id.into_values().collect())
}

fn relation_fact_hit(relation: Relation, weight: f64) -> GraphContextHit {
    GraphContextHit {
        score: relation.confidence * weight,
        kind: GraphContextKind::Fact,
        text: format!(
            "{} --{:?}--> {} ({})",
            relation.from_id.to_sql(),
            relation.kind,
            relation.to_id.to_sql(),
            relation
                .justification
                .clone()
                .unwrap_or_else(|| "graph relation".to_string())
        ),
        entity_ids: vec![relation.from_id.to_sql(), relation.to_id.to_sql()],
        relation_ids: vec![relation.id.to_sql()],
        community_id: None,
    }
}

pub fn graph_context_blocks(context: &[GraphContextHit]) -> Vec<(String, String)> {
    context
        .iter()
        .map(|hit| {
            let prefix = match hit.kind {
                GraphContextKind::Fact => "graph:fact",
                GraphContextKind::Community => "community",
            };
            let id = hit
                .community_id
                .clone()
                .unwrap_or_else(|| hit.relation_ids.first().cloned().unwrap_or_default());
            (format!("{prefix}:{id}"), hit.text.clone())
        })
        .collect()
}

pub async fn expand_chunks_from_communities(
    db: &DB,
    case_id: &RecordId,
    context: &[GraphContextHit],
    top_k: u32,
) -> anyhow::Result<Vec<meada_core::RetrievedChunkHit>> {
    let mut evidence_ids = std::collections::HashSet::new();
    for hit in context {
        if hit.kind != GraphContextKind::Community {
            continue;
        }
        for entity_id in &hit.entity_ids {
            if let Ok(id) = RecordId::parse_simple(entity_id) {
                let mentions = entities::list_mentions_by_entity(db, &id).await?;
                for mention in mentions {
                    if let Some(evidence_id) = mention.evidence_id {
                        evidence_ids.insert(evidence_id.to_sql());
                    }
                }
            }
        }
    }

    let mut hits = Vec::new();
    for evidence_key in evidence_ids.into_iter().take(top_k as usize) {
        let chunk_hits = retrieve_keyword(
            db,
            case_id,
            "",
            3,
            &meada_core::RetrieveFilters {
                evidence_id: Some(evidence_key.clone()),
                ..Default::default()
            },
        )
        .await?;
        hits.extend(chunk_hits);
    }
    Ok(hits)
}
