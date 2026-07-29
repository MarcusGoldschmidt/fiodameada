use std::collections::HashMap;

use crate::DB;
use crate::query::take_vec;
use anyhow::Context;
use meada_core::{
    build_artifact_search_text, build_evidence_search_text, extract_indexable_body_text,
    extract_snippet, fallback_term_score, looks_like_hash, Evidence,
};
use meada_storage::StorageService;
use serde::Deserialize;
use surrealdb::types::{RecordId, RecordIdKey, SurrealValue, ToSql, object};

#[derive(Debug, Clone)]
pub struct SearchMatch {
    pub field: String,
    pub snippet: Option<String>,
    pub artifact_id: Option<String>,
    pub artifact_group: Option<String>,
    pub artifact_key: Option<String>,
}

#[derive(Debug, Clone)]
pub struct EvidenceSearchHit {
    pub evidence: Evidence,
    pub score: f64,
    pub matches: Vec<SearchMatch>,
}

pub struct SearchPage {
    pub items: Vec<EvidenceSearchHit>,
    pub total: u64,
}

#[derive(Debug, Deserialize, SurrealValue)]
struct EvidenceFtsRow {
    id: RecordId,
    search_text: Option<String>,
    score: Option<f64>,
    highlight: Option<String>,
}

#[derive(Debug, Deserialize, SurrealValue)]
struct ArtifactFtsRow {
    id: RecordId,
    evidence_id: RecordId,
    artifact_group: String,
    artifact_key: String,
    search_text: Option<String>,
    score: Option<f64>,
    highlight: Option<String>,
}

struct AggregatedHit {
    evidence: Evidence,
    score: f64,
    matches: Vec<SearchMatch>,
}

impl AggregatedHit {
    fn upsert_match(
        &mut self,
        score: f64,
        field: &str,
        snippet: Option<String>,
        artifact_id: Option<String>,
        artifact_group: Option<String>,
        artifact_key: Option<String>,
    ) {
        if score > self.score {
            self.score = score;
        }
        self.matches.push(SearchMatch {
            field: field.to_string(),
            snippet,
            artifact_id,
            artifact_group,
            artifact_key,
        });
    }
}

pub async fn rebuild_search_text_for_case(
    db: &DB,
    case_id: &RecordId,
    storage: Option<&dyn StorageService>,
) -> anyhow::Result<()> {
    let evidences = crate::evidences::list_evidences_by_case(db, case_id).await?;
    for evidence in evidences {
        let body_text = load_evidence_body_text(&evidence, storage).await;
        let search_text = build_evidence_search_text(
            &evidence.source_key,
            &evidence.hash(),
            &evidence.properties,
            body_text.as_deref(),
        );
        db.query("UPDATE $id SET search_text = $search_text")
            .bind(object! {
                id: evidence.id.clone(),
                search_text: search_text,
            })
            .await
            .context("failed to backfill evidence search_text")?;
    }

    let artifacts = crate::artifacts::list_artifacts_by_case(db, case_id).await?;
    for artifact in artifacts {
        let search_text = build_artifact_search_text(
            artifact.artifact_group.as_str(),
            &artifact.artifact_key,
            &artifact.properties,
            &artifact.value.0,
        );
        db.query("UPDATE $id SET search_text = $search_text")
            .bind(object! {
                id: artifact.id.clone(),
                search_text: search_text,
            })
            .await
            .context("failed to backfill artifact search_text")?;
    }

    Ok(())
}

async fn case_needs_search_backfill(db: &DB, case_id: &RecordId) -> anyhow::Result<bool> {
    let mut response = db
        .query(
            "SELECT count() AS total FROM evidence
             WHERE case_id = $case_id AND (search_text IS NONE OR search_text = '')
             GROUP ALL",
        )
        .bind(object! { case_id: case_id.clone() })
        .await
        .context("failed to check evidence search_text backfill")?;

    let evidence_missing: Option<i64> = response.take((0, "total"))?;

    let mut response = db
        .query(
            "SELECT count() AS total FROM artifact
             WHERE case_id = $case_id AND (search_text IS NONE OR search_text = '')
             GROUP ALL",
        )
        .bind(object! { case_id: case_id.clone() })
        .await
        .context("failed to check artifact search_text backfill")?;

    let artifact_missing: Option<i64> = response.take((0, "total"))?;
    Ok(evidence_missing.unwrap_or(0) + artifact_missing.unwrap_or(0) > 0)
}

pub async fn search_evidences(
    db: &DB,
    case_id: &RecordId,
    query: &str,
    limit: u32,
    offset: u32,
    storage: Option<&dyn StorageService>,
) -> anyhow::Result<SearchPage> {
    let query = query.trim();
    if query.len() < 2 {
        anyhow::bail!("query must be at least 2 characters");
    }

    if case_needs_search_backfill(db, case_id).await? {
        rebuild_search_text_for_case(db, case_id, storage).await?;
    }

    let mut hits: HashMap<RecordId, AggregatedHit> = HashMap::new();

    if looks_like_hash(query) {
        let hash_hits = search_by_hash(db, case_id, query).await?;
        for evidence in hash_hits {
            let snippet = extract_snippet(
                &build_evidence_search_text(
                    &evidence.source_key,
                    &evidence.hash(),
                    &evidence.properties,
                    None,
                ),
                query,
                40,
            );
            hits.entry(evidence.id.clone())
                .or_insert(AggregatedHit {
                    evidence,
                    score: 0.0,
                    matches: Vec::new(),
                })
                .upsert_match(100.0, "hash", snippet, None, None, None);
        }
    }

    for row in search_evidence_fts(db, case_id, query).await? {
        let score = normalize_score(row.score, row.search_text.as_deref(), query);
        let evidence = crate::evidences::get_evidence(db, &row.id)
            .await?
            .context("evidence from fts row not found")?;
        let snippet = row
            .highlight
            .or_else(|| row.search_text.as_deref().and_then(|text| extract_snippet(text, query, 40)));
        hits.entry(evidence.id.clone())
            .or_insert(AggregatedHit {
                evidence,
                score: 0.0,
                matches: Vec::new(),
            })
            .upsert_match(score, "evidence.search_text", snippet, None, None, None);
    }

    for row in search_artifact_fts(db, case_id, query).await? {
        let score = normalize_score(row.score, row.search_text.as_deref(), query);
        let evidence = crate::evidences::get_evidence(db, &row.evidence_id)
            .await?
            .context("evidence from artifact fts row not found")?;
        let snippet = row.highlight.or_else(|| {
            row.search_text
                .as_deref()
                .and_then(|text| extract_snippet(text, query, 40))
        });
        hits.entry(evidence.id.clone())
            .or_insert(AggregatedHit {
                evidence,
                score: 0.0,
                matches: Vec::new(),
            })
            .upsert_match(
                score,
                "artifact.search_text",
                snippet,
                Some(record_id_to_string(&row.id)),
                Some(row.artifact_group.clone()),
                Some(row.artifact_key.clone()),
            );
    }

    let mut merged: Vec<AggregatedHit> = hits.into_values().collect();
    merged.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.evidence.source_key.cmp(&b.evidence.source_key))
    });

    let total = merged.len() as u64;
    let offset = offset as usize;
    let limit = limit as usize;
    let items = merged
        .into_iter()
        .skip(offset)
        .take(limit)
        .map(|hit| EvidenceSearchHit {
            evidence: hit.evidence,
            score: hit.score,
            matches: hit.matches,
        })
        .collect();

    Ok(SearchPage { items, total })
}

async fn search_by_hash(
    db: &DB,
    case_id: &RecordId,
    query: &str,
) -> anyhow::Result<Vec<Evidence>> {
    let q = query.to_ascii_lowercase();
    let mut response = db
        .query(
            "SELECT * FROM evidence
             WHERE case_id = $case_id
               AND (
                 string::lowercase(hash_md5) = $q
                 OR string::lowercase(hash_sha1) = $q
                 OR string::lowercase(hash_sha256) = $q
               )",
        )
        .bind(object! {
            case_id: case_id.clone(),
            q: q,
        })
        .await
        .context("failed to search evidence by hash")?;

    take_vec(&mut response)
}

async fn search_evidence_fts(
    db: &DB,
    case_id: &RecordId,
    query: &str,
) -> anyhow::Result<Vec<EvidenceFtsRow>> {
    let mut response = db
        .query(
            "SELECT
                id,
                search_text,
                search::score(0) AS score,
                search::highlight('<mark>', '</mark>', 0) AS highlight
             FROM evidence
             WHERE case_id = $case_id AND search_text @0@ $query
             ORDER BY score DESC",
        )
        .bind(object! {
            case_id: case_id.clone(),
            query: query,
        })
        .await
        .context("failed to fts search evidence")?;

    take_vec(&mut response)
}

async fn search_artifact_fts(
    db: &DB,
    case_id: &RecordId,
    query: &str,
) -> anyhow::Result<Vec<ArtifactFtsRow>> {
    let mut response = db
        .query(
            "SELECT
                id,
                evidence_id,
                artifact_group,
                artifact_key,
                search_text,
                search::score(0) AS score,
                search::highlight('<mark>', '</mark>', 0) AS highlight
             FROM artifact
             WHERE case_id = $case_id AND search_text @0@ $query
             ORDER BY score DESC",
        )
        .bind(object! {
            case_id: case_id.clone(),
            query: query,
        })
        .await
        .context("failed to fts search artifacts")?;

    take_vec(&mut response)
}

fn normalize_score(bm25: Option<f64>, search_text: Option<&str>, query: &str) -> f64 {
    let score = bm25.unwrap_or(0.0);
    if score > 0.0 {
        return score;
    }
    search_text
        .map(|text| fallback_term_score(text, query))
        .filter(|score| *score > 0.0)
        .unwrap_or(0.01)
}

fn record_id_to_string(id: &RecordId) -> String {
    let key = match &id.key {
        RecordIdKey::String(s) => s.clone(),
        RecordIdKey::Uuid(u) => u.to_string(),
        RecordIdKey::Number(n) => n.to_string(),
        _ => return id.to_sql(),
    };
    format!("{}:{}", id.table, key)
}

async fn load_evidence_body_text(
    evidence: &Evidence,
    storage: Option<&dyn StorageService>,
) -> Option<String> {
    let mime = evidence
        .mime_type
        .as_deref()
        .or(evidence.storage_content_type.as_deref())?;

    let bytes = if let Some(key) = evidence.storage_key.as_deref() {
        let storage = storage?;
        storage.get(key).await.ok()?
    } else if let Some(path) = evidence.local_path.as_deref() {
        tokio::fs::read(path).await.ok()?
    } else {
        return None;
    };

    extract_indexable_body_text(Some(mime), &evidence.properties, &bytes)
}
