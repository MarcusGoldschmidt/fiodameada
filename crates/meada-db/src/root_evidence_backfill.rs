use crate::DB;
use crate::query::take_vec;
use anyhow::Context;
use meada_core::Evidence;
use surrealdb::types::{RecordId, object};
use std::collections::HashMap;

pub async fn backfill_root_evidence_ids(db: &DB) -> anyhow::Result<()> {
    if needs_evidence_backfill(db).await? {
        backfill_evidence_roots(db).await?;
    }

    if needs_artifact_backfill(db).await? {
        backfill_artifact_roots(db).await?;
    }

    if needs_mention_backfill(db).await? {
        backfill_mention_roots(db).await?;
    }

    Ok(())
}

async fn backfill_evidence_roots(db: &DB) -> anyhow::Result<()> {
    let mut response = db
        .query("SELECT * FROM evidence")
        .await
        .context("failed to list evidences for root backfill")?;
    let evidences: Vec<Evidence> = take_vec(&mut response)?;

    let by_id: HashMap<RecordId, &Evidence> = evidences.iter().map(|e| (e.id.clone(), e)).collect();

    for evidence in &evidences {
        if evidence.parent_evidence_id.is_none() || evidence.root_evidence_id.is_some() {
            continue;
        }

        let root_id = resolve_root(&by_id, evidence)?;
        db.query("UPDATE $id SET root_evidence_id = $root_id")
            .bind(object! {
                id: evidence.id.clone(),
                root_id: root_id,
            })
            .await
            .context("failed to backfill evidence root_evidence_id")?;
    }

    Ok(())
}

async fn backfill_artifact_roots(db: &DB) -> anyhow::Result<()> {
    let mut response = db
        .query("SELECT * FROM artifact WHERE root_evidence_id IS NONE")
        .await
        .context("failed to list artifacts for root backfill")?;
    let artifacts: Vec<meada_core::Artifact> = take_vec(&mut response)?;

    for artifact in artifacts {
        let evidence = crate::evidences::get_evidence(db, &artifact.evidence_id)
            .await?
            .context("artifact evidence not found during backfill")?;

        db.query("UPDATE $id SET root_evidence_id = $root_evidence_id")
            .bind(object! {
                id: artifact.id.clone(),
                root_evidence_id: evidence.root_evidence_id,
            })
            .await
            .context("failed to backfill artifact root_evidence_id")?;
    }

    Ok(())
}

async fn backfill_mention_roots(db: &DB) -> anyhow::Result<()> {
    let mut response = db
        .query("SELECT * FROM mention WHERE root_evidence_id IS NONE AND evidence_id IS NOT NONE")
        .await
        .context("failed to list mentions for root backfill")?;
    let mentions: Vec<meada_core::Mention> = take_vec(&mut response)?;

    for mention in mentions {
        let Some(evidence_id) = mention.evidence_id.as_ref() else {
            continue;
        };
        let evidence = crate::evidences::get_evidence(db, evidence_id)
            .await?
            .context("mention evidence not found during backfill")?;

        db.query("UPDATE $id SET root_evidence_id = $root_evidence_id")
            .bind(object! {
                id: mention.id.clone(),
                root_evidence_id: evidence.root_evidence_id,
            })
            .await
            .context("failed to backfill mention root_evidence_id")?;
    }

    Ok(())
}

async fn needs_evidence_backfill(db: &DB) -> anyhow::Result<bool> {
    let mut response = db
        .query(
            "SELECT count() AS total FROM evidence
             WHERE parent_evidence_id IS NOT NONE AND root_evidence_id IS NONE
             GROUP ALL",
        )
        .await
        .context("failed to check evidence root backfill")?;

    let total: Option<i64> = response.take((0, "total"))?;
    Ok(total.unwrap_or(0) > 0)
}

async fn needs_artifact_backfill(db: &DB) -> anyhow::Result<bool> {
    let mut response = db
        .query(
            "SELECT count() AS total FROM artifact
             WHERE root_evidence_id IS NONE
             GROUP ALL",
        )
        .await
        .context("failed to check artifact root backfill")?;

    let total: Option<i64> = response.take((0, "total"))?;
    Ok(total.unwrap_or(0) > 0)
}

async fn needs_mention_backfill(db: &DB) -> anyhow::Result<bool> {
    let mut response = db
        .query(
            "SELECT count() AS total FROM mention
             WHERE root_evidence_id IS NONE AND evidence_id IS NOT NONE
             GROUP ALL",
        )
        .await
        .context("failed to check mention root backfill")?;

    let total: Option<i64> = response.take((0, "total"))?;
    Ok(total.unwrap_or(0) > 0)
}

fn resolve_root<'a>(
    by_id: &HashMap<RecordId, &'a Evidence>,
    evidence: &'a Evidence,
) -> anyhow::Result<RecordId> {
    let mut current = evidence;
    loop {
        let Some(parent_id) = current.parent_evidence_id.as_ref() else {
            anyhow::bail!("derived evidence missing parent in backfill");
        };
        let parent = by_id
            .get(parent_id)
            .context("parent evidence missing in backfill snapshot")?;
        if parent.parent_evidence_id.is_none() {
            return Ok(parent_id.clone());
        }
        if let Some(root_id) = parent.root_evidence_id.as_ref() {
            return Ok(root_id.clone());
        }
        current = parent;
    }
}
