use crate::case_validate::ensure_case_exists;
use crate::query::{take_one, take_option, take_vec};
use crate::DB;
use anyhow::Context;
use meada_core::{GraphCommunity, UpsertGraphCommunityInput};
use surrealdb::types::{RecordId, SurrealValue, object};
use uuid::Uuid;

#[tracing::instrument(skip(db, input))]
pub async fn upsert_graph_community(
    db: &DB,
    input: UpsertGraphCommunityInput,
) -> anyhow::Result<GraphCommunity> {
    ensure_case_exists(db, &input.case_id).await?;

    let mut find = db
        .query(
            "SELECT id FROM graph_community
            WHERE case_id = $case_id AND label = $label
            LIMIT 1",
        )
        .bind(object! {
            case_id: input.case_id.clone(),
            label: input.label.clone(),
        })
        .await
        .context("failed to find graph community")?;

    #[derive(SurrealValue, Debug)]
    struct IdRow {
        id: RecordId,
    }

    let existing: Vec<IdRow> = take_vec(&mut find)?;
    let id = existing
        .into_iter()
        .next()
        .map(|row| row.id)
        .unwrap_or_else(|| RecordId::new("graph_community", Uuid::new_v4().to_string()));

    let mut response = db
        .query(
            "UPSERT $id SET
                case_id = $case_id,
                label = $label,
                entity_ids = $entity_ids,
                relation_ids = $relation_ids,
                summary = $summary,
                summary_embedding = $summary_embedding,
                member_count = $member_count,
                metadata = $metadata,
                updated_at = time::now(),
                created_at = IF created_at != NONE THEN created_at ELSE time::now() END
            RETURN AFTER",
        )
        .bind(object! {
            id: id.clone(),
            case_id: input.case_id,
            label: input.label,
            entity_ids: input.entity_ids,
            relation_ids: input.relation_ids,
            summary: input.summary,
            summary_embedding: input.summary_embedding,
            member_count: input.member_count,
            metadata: input.metadata,
        })
        .await
        .context("failed to upsert graph community")?;
    take_one(&mut response, "graph community upsert returned no record")
}

#[tracing::instrument(skip(db))]
pub async fn list_graph_communities_by_case(
    db: &DB,
    case_id: &RecordId,
) -> anyhow::Result<Vec<GraphCommunity>> {
    let mut response = db
        .query("SELECT * FROM graph_community WHERE case_id = $case_id ORDER BY member_count DESC")
        .bind(object! { case_id: case_id.clone() })
        .await
        .context("failed to list graph communities")?;
    take_vec(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn get_graph_community(
    db: &DB,
    id: &RecordId,
) -> anyhow::Result<Option<GraphCommunity>> {
    let mut response = db
        .query("SELECT * FROM $id")
        .bind(object! { id: id.clone() })
        .await
        .context("failed to fetch graph community")?;
    take_option(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn delete_graph_communities_by_case(
    db: &DB,
    case_id: &RecordId,
) -> anyhow::Result<()> {
    db.query("DELETE graph_community WHERE case_id = $case_id")
        .bind(object! { case_id: case_id.clone() })
        .await
        .context("failed to delete graph communities")?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct CommunitySearchHit {
    pub score: f64,
    pub community: GraphCommunity,
}

#[tracing::instrument(skip(db))]
pub async fn search_communities_keyword(
    db: &DB,
    case_id: &RecordId,
    query: &str,
    top_k: u32,
) -> anyhow::Result<Vec<CommunitySearchHit>> {
    let mut response = db
        .query(
            "SELECT
                id,
                math::max(0, search::score(0)) AS score,
                summary AS summary
            FROM graph_community
            WHERE case_id = $case_id AND summary @0@ $query
            ORDER BY score DESC
            LIMIT $top_k",
        )
        .bind(object! {
            case_id: case_id.clone(),
            query: query.to_string(),
            top_k: top_k as i64,
        })
        .await
        .context("failed keyword community search")?;

    #[derive(SurrealValue, Debug)]
    struct ScoredId {
        id: RecordId,
        score: f64,
    }

    let scored: Vec<ScoredId> = take_vec(&mut response)?;
    let mut hits = Vec::with_capacity(scored.len());
    for row in scored {
        if let Some(community) = get_graph_community(db, &row.id).await? {
            hits.push(CommunitySearchHit {
                score: row.score,
                community,
            });
        }
    }
    Ok(hits)
}

#[tracing::instrument(skip(db, query_embedding))]
pub async fn search_communities_semantic(
    db: &DB,
    case_id: &RecordId,
    query_embedding: &[f32],
    top_k: u32,
) -> anyhow::Result<Vec<CommunitySearchHit>> {
    let mut response = db
        .query(
            "SELECT
                id,
                math::round(1.0 / (1.0 + vector::distance::cosine(summary_embedding, $query_embedding)), 6) AS score
            FROM graph_community
            WHERE case_id = $case_id AND summary_embedding != NONE
            ORDER BY score DESC
            LIMIT $top_k",
        )
        .bind(object! {
            case_id: case_id.clone(),
            query_embedding: query_embedding.to_vec(),
            top_k: top_k as i64,
        })
        .await
        .context("failed semantic community search")?;

    #[derive(SurrealValue, Debug)]
    struct ScoredId {
        id: RecordId,
        score: f64,
    }

    let scored: Vec<ScoredId> = take_vec(&mut response)?;
    let mut hits = Vec::with_capacity(scored.len());
    for row in scored {
        if let Some(community) = get_graph_community(db, &row.id).await? {
            hits.push(CommunitySearchHit {
                score: row.score,
                community,
            });
        }
    }
    Ok(hits)
}

#[tracing::instrument(skip(db))]
pub async fn update_community_embedding(
    db: &DB,
    id: &RecordId,
    embedding: Vec<f32>,
) -> anyhow::Result<()> {
    db.query(
        "UPDATE $id SET summary_embedding = $embedding, updated_at = time::now()",
    )
    .bind(object! {
        id: id.clone(),
        embedding: embedding,
    })
    .await
    .context("failed to update community embedding")?;
    Ok(())
}
