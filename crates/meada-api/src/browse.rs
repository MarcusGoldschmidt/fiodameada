use anyhow::{Context, bail};
use meada::DB;
use meada::core::JobStatus;
use meada_worker::parse_record_id;
use surrealdb::types::RecordId;
use tracing::Instrument;

use crate::views::{
    ArtifactView, CaseView, EvidenceDetailView, EvidenceView, EvidencesListResult, JobDetailView,
    JobView, Paginated, SourceView, evidence_detail, job_detail, job_references_evidence,
};

#[tracing::instrument(skip(db))]
pub async fn list_cases(db: &DB) -> anyhow::Result<Vec<CaseView>> {
    let cases = meada::db::cases::list_cases(db)
        .await
        .context("failed to list cases")?;
    Ok(cases.iter().map(CaseView::from).collect())
}

#[tracing::instrument(skip(db), fields(case_id = %id))]
pub async fn get_case(db: &DB, id: &str) -> anyhow::Result<Option<CaseView>> {
    let case_id = parse_record_id(id)?;
    let case = meada::db::cases::get_case(db, &case_id)
        .await
        .context("failed to fetch case")?;
    Ok(case.as_ref().map(CaseView::from))
}

#[tracing::instrument(skip(db), fields(case_id = ?case_id))]
pub async fn list_sources(db: &DB, case_id: Option<&str>) -> anyhow::Result<Vec<SourceView>> {
    let sources = match case_id {
        Some(case_id) => {
            let case_id = parse_record_id(case_id)?;
            meada::db::sources::list_sources_by_case(db, &case_id)
                .await
                .context("failed to list sources by case")?
        }
        None => meada::db::sources::list_sources(db)
            .await
            .context("failed to list sources")?,
    };
    Ok(sources.iter().map(SourceView::from).collect())
}

#[tracing::instrument(skip(db), fields(source_id = %id))]
pub async fn get_source(db: &DB, id: &str) -> anyhow::Result<Option<SourceView>> {
    let source_id = parse_record_id(id)?;
    let source = meada::db::sources::get_source(db, &source_id)
        .await
        .context("failed to fetch source")?;
    Ok(source.as_ref().map(SourceView::from))
}

pub async fn list_evidences(
    db: &DB,
    case_id: Option<&str>,
    source_id: Option<&str>,
    parent_id: Option<&str>,
    roots_only: bool,
    limit: Option<u32>,
    offset: Option<u32>,
) -> anyhow::Result<EvidencesListResult> {
    let span = tracing::info_span!(
        "list_evidences",
        case_id = ?case_id,
        source_id = ?source_id,
        parent_id = ?parent_id,
        roots_only,
        limit = ?limit,
        offset = ?offset,
    );
    async {
    if roots_only {
        if let (Some(source_id), Some(limit)) = (source_id, limit) {
            if !(1..=200).contains(&limit) {
                bail!("limit must be between 1 and 200");
            }
            let source_id = parse_record_id(source_id)?;
            let offset = offset.unwrap_or(0);
            let page = meada::db::evidences::list_root_evidences_by_source_paged(
                db,
                &source_id,
                limit,
                offset,
            )
            .await
            .context("failed to list root evidences by source")?;

            return Ok(EvidencesListResult::Paginated(Paginated {
                items: page.items.iter().map(EvidenceView::from).collect(),
                total: page.total,
                limit,
                offset,
            }));
        }
    }

    let evidences = if let Some(parent_id) = parent_id {
        let parent_id = parse_record_id(parent_id)?;
        meada::db::evidences::list_evidences_by_parent(db, &parent_id)
            .await
            .context("failed to list evidences by parent")?
    } else if let Some(source_id) = source_id {
        let source_id = parse_record_id(source_id)?;
        if roots_only {
            meada::db::evidences::list_root_evidences_by_source(db, &source_id)
                .await
                .context("failed to list root evidences by source")?
        } else {
            meada::db::evidences::list_evidences_by_source(db, &source_id)
                .await
                .context("failed to list evidences by source")?
        }
    } else if let Some(case_id) = case_id {
        let case_id = parse_record_id(case_id)?;
        meada::db::evidences::list_evidences_by_case(db, &case_id)
            .await
            .context("failed to list evidences by case")?
    } else {
        bail!("evidences requires case_id, source_id, or parent_evidence_id");
    };

    Ok(EvidencesListResult::List(
        evidences.iter().map(EvidenceView::from).collect(),
    ))
    }
    .instrument(span)
    .await
}

pub async fn get_evidence_detail(db: &DB, id: &str) -> anyhow::Result<EvidenceDetailView> {
    let span = tracing::info_span!("get_evidence_detail", evidence_id = %id);
    async {
    let evidence_id = parse_record_id(id)?;
    let evidence = meada::db::evidences::get_evidence(db, &evidence_id)
        .await
        .context("failed to fetch evidence")?
        .context("evidence not found")?;

    let artifacts = meada::db::artifacts::list_artifacts_by_evidence(db, &evidence_id)
        .await
        .context("failed to list artifacts")?;
    let extractor_runs =
        meada::db::extractor_runs::list_extractor_runs_by_evidence(db, &evidence_id)
            .await
            .context("failed to list extractor runs")?;
    let children = meada::db::evidences::list_evidences_by_parent(db, &evidence_id)
        .await
        .context("failed to list child evidences")?;
    let jobs = related_jobs(db, &evidence.case_id, &evidence_id).await?;

    Ok(evidence_detail(
        &evidence,
        artifacts,
        extractor_runs,
        children,
        jobs,
    ))
    }
    .instrument(span)
    .await
}

pub async fn list_jobs(
    db: &DB,
    case_id: &str,
    topic: Option<&str>,
    status: Option<&str>,
) -> anyhow::Result<Vec<JobView>> {
    let span = tracing::info_span!(
        "list_jobs",
        case_id = %case_id,
        topic = ?topic,
        status = ?status,
    );
    async {
    let case_id = parse_record_id(case_id)?;
    let status = match status {
        Some(value) => Some(parse_job_status(value)?),
        None => None,
    };

    let jobs = meada::db::jobs::list_jobs_by_case(
        db,
        meada::db::jobs::ListJobsFilter {
            case_id: &case_id,
            topic,
            status,
            limit: None,
        },
    )
    .await
    .context("failed to list jobs")?;

    Ok(jobs.iter().map(JobView::from).collect())
    }
    .instrument(span)
    .await
}

pub async fn get_job_detail(db: &DB, id: &str) -> anyhow::Result<JobDetailView> {
    let span = tracing::info_span!("get_job_detail", job_id = %id);
    async {
    let job_id = parse_record_id(id)?;
    let job = meada::db::jobs::get_job(db, &job_id)
        .await
        .context("failed to fetch job")?
        .context("job not found")?;
    let events = meada::db::job_events::list_job_events(db, &job_id)
        .await
        .context("failed to list job events")?;

    Ok(job_detail(&job, events))
    }
    .instrument(span)
    .await
}

#[tracing::instrument(skip(db), fields(case_id = ?case_id, evidence_id = ?evidence_id))]
pub async fn list_artifacts(
    db: &DB,
    case_id: Option<&str>,
    evidence_id: Option<&str>,
) -> anyhow::Result<Vec<ArtifactView>> {
    let artifacts = if let Some(evidence_id) = evidence_id {
        let evidence_id = parse_record_id(evidence_id)?;
        meada::db::artifacts::list_artifacts_by_evidence(db, &evidence_id)
            .await
            .context("failed to list artifacts by evidence")?
    } else if let Some(case_id) = case_id {
        let case_id = parse_record_id(case_id)?;
        meada::db::artifacts::list_artifacts_by_case(db, &case_id)
            .await
            .context("failed to list artifacts by case")?
    } else {
        bail!("artifacts requires case_id or evidence_id");
    };

    Ok(artifacts.iter().map(ArtifactView::from).collect())
}

#[tracing::instrument(skip(db), fields(artifact_id = %id))]
pub async fn get_artifact(db: &DB, id: &str) -> anyhow::Result<ArtifactView> {
    let artifact_id = parse_record_id(id)?;
    let artifact = meada::db::artifacts::get_artifact(db, &artifact_id)
        .await
        .context("failed to fetch artifact")?
        .context("artifact not found")?;

    Ok(ArtifactView::from(&artifact))
}

#[tracing::instrument(skip(db), fields(case_id = ?case_id, evidence_id = ?evidence_id))]
async fn related_jobs(
    db: &DB,
    case_id: &RecordId,
    evidence_id: &RecordId,
) -> anyhow::Result<Vec<meada::core::Job>> {
    let jobs = meada::db::jobs::list_jobs_by_case(
        db,
        meada::db::jobs::ListJobsFilter {
            case_id,
            topic: None,
            status: None,
            limit: None,
        },
    )
    .await?;

    Ok(jobs
        .into_iter()
        .filter(|job| job_references_evidence(job, evidence_id))
        .collect())
}

pub fn parse_job_status(value: &str) -> anyhow::Result<JobStatus> {
    match value {
        "Queued" | "queued" => Ok(JobStatus::Queued),
        "Running" | "running" => Ok(JobStatus::Running),
        "Retrying" | "retrying" => Ok(JobStatus::Retrying),
        "Completed" | "completed" => Ok(JobStatus::Completed),
        "Dead" | "dead" => Ok(JobStatus::Dead),
        "Cancelled" | "cancelled" => Ok(JobStatus::Cancelled),
        "Skipped" | "skipped" => Ok(JobStatus::Skipped),
        other => bail!("invalid job status: {other}"),
    }
}
