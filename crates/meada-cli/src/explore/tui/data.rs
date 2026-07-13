use anyhow::Context;
use meada::DB;

use meada_api::{get_evidence_detail, ArtifactView, EvidenceDetailView};
use super::app::{DetailTab, ExploreApp, View};

pub async fn refresh(app: &mut ExploreApp, db: &DB) -> anyhow::Result<()> {
    match app.current_view().clone() {
        View::Cases => {
            app.cases = meada::db::cases::list_cases(db)
                .await
                .context("failed to list cases")?;
            app.sources.clear();
            app.evidences.clear();
            app.evidence_detail = None;
        }
        View::Sources { case_id, .. } => {
            app.sources = meada::db::sources::list_sources_by_case(db, &case_id)
                .await
                .context("failed to list sources")?;
            app.evidences.clear();
            app.evidence_detail = None;
        }
        View::Evidences { source_id, .. } => {
            app.evidences = meada::db::evidences::list_evidences_by_source(db, &source_id)
                .await
                .context("failed to list evidences")?;
            app.evidence_detail = None;
        }
        View::EvidenceDetail { evidence_id } => {
            app.evidence_detail = Some(load_evidence_detail(db, &evidence_id).await?);
            app.artifact_detail = None;
        }
        View::ArtifactDetail { artifact_id } => {
            app.artifact_detail = Some(load_artifact_detail(db, &artifact_id).await?);
        }
    }

    app.clamp_selection();
    Ok(())
}

pub async fn drill_in(app: &mut ExploreApp, db: &DB) -> anyhow::Result<()> {
    match app.current_view().clone() {
        View::Cases => {
            let Some(case) = app.cases.get(app.selected).cloned() else {
                return Ok(());
            };
            app.view_stack.push(View::Sources {
                case_id: case.id.clone(),
                case_name: case.name.clone(),
            });
            app.selected = 0;
        }
        View::Sources { case_id, .. } => {
            let Some(source) = app.sources.get(app.selected).cloned() else {
                return Ok(());
            };
            app.view_stack.push(View::Evidences {
                _case_id: case_id,
                source_id: source.id.clone(),
                source_name: source.name.clone(),
            });
            app.selected = 0;
        }
        View::Evidences { .. } => {
            let Some(evidence) = app.evidences.get(app.selected).cloned() else {
                return Ok(());
            };
            app.view_stack.push(View::EvidenceDetail {
                evidence_id: evidence.id.clone(),
            });
            app.detail_tab = super::app::DetailTab::Summary;
            app.detail_artifact_selected = 0;
        }
        View::EvidenceDetail { .. } => {
            if app.detail_tab != DetailTab::Artifacts {
                return Ok(());
            }
            let Some(detail) = app.evidence_detail.as_ref() else {
                return Ok(());
            };
            let Some(artifact) = detail.artifacts.get(app.detail_artifact_selected) else {
                return Ok(());
            };
            let artifact_id = meada_worker::parse_record_id(&artifact.id)?;
            app.view_stack.push(View::ArtifactDetail { artifact_id });
            app.selected = 0;
        }
        View::ArtifactDetail { .. } => {}
    }

    refresh(app, db).await
}

async fn load_evidence_detail(
    db: &DB,
    evidence_id: &surrealdb::types::RecordId,
) -> anyhow::Result<EvidenceDetailView> {
    Ok(get_evidence_detail(db, &meada_worker::record_id_to_string(evidence_id)).await?)
}

async fn load_artifact_detail(
    db: &DB,
    artifact_id: &surrealdb::types::RecordId,
) -> anyhow::Result<ArtifactView> {
    let artifact = meada::db::artifacts::get_artifact(db, artifact_id)
        .await
        .context("failed to fetch artifact")?
        .context("artifact not found")?;

    Ok(ArtifactView::from(&artifact))
}
