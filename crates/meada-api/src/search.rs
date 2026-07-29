use anyhow::{Context, bail};
use meada::DB;
use meada_storage::StorageService;
use meada_worker::parse_record_id;

use crate::views::{EvidenceSearchHitView, EvidenceView, Paginated, SearchMatchView};

pub async fn search_evidences(
    db: &DB,
    storage: Option<&dyn StorageService>,
    case_id: &str,
    query: &str,
    limit: Option<u32>,
    offset: Option<u32>,
) -> anyhow::Result<Paginated<EvidenceSearchHitView>> {
    let query = query.trim();
    if query.len() < 2 {
        bail!("query must be at least 2 characters");
    }

    let limit = limit.unwrap_or(50);
    if !(1..=200).contains(&limit) {
        bail!("limit must be between 1 and 200");
    }
    let offset = offset.unwrap_or(0);

    let case_id = parse_record_id(case_id)?;
    let page = meada::db::search::search_evidences(db, &case_id, query, limit, offset, storage)
        .await
        .context("failed to search evidences")?;

    Ok(Paginated {
        items: page
            .items
            .iter()
            .map(EvidenceSearchHitView::from)
            .collect(),
        total: page.total,
        limit,
        offset,
    })
}

impl From<&meada::db::search::EvidenceSearchHit> for EvidenceSearchHitView {
    fn from(hit: &meada::db::search::EvidenceSearchHit) -> Self {
        Self {
            score: hit.score,
            evidence: EvidenceView::from(&hit.evidence),
            matches: hit.matches.iter().map(SearchMatchView::from).collect(),
        }
    }
}

impl From<&meada::db::search::SearchMatch> for SearchMatchView {
    fn from(value: &meada::db::search::SearchMatch) -> Self {
        Self {
            field: value.field.clone(),
            snippet: value.snippet.clone(),
            artifact_id: value.artifact_id.clone(),
            artifact_group: value.artifact_group.clone(),
            artifact_key: value.artifact_key.clone(),
        }
    }
}
