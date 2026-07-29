use anyhow::{Context, bail};
use meada::DB;
use meada::core::JobStatus;
use meada_worker::{parse_record_id, record_id_to_string};
use surrealdb::types::RecordId;
use tracing::Instrument;

use crate::graph::entity_view_from_id;
use crate::llm_calls::{list_evidence_llm_traces, list_job_llm_traces};
use crate::views::{
    ArtifactView, CaseView, EvidenceDetailView, EvidenceView, EvidencesListResult,
    ExtractorRunDetailView, JobDetailView, JobView, LoaderPaginationDetailView, Paginated,
    SourceView, evidence_detail, extractor_run_detail, job_detail, job_references_evidence,
    loader_pagination_detail, mention_view,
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
    root_id: Option<&str>,
    roots_only: bool,
    limit: Option<u32>,
    offset: Option<u32>,
) -> anyhow::Result<EvidencesListResult> {
    let span = tracing::info_span!(
        "list_evidences",
        case_id = ?case_id,
        source_id = ?source_id,
        parent_id = ?parent_id,
        root_id = ?root_id,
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

    let evidences = if let Some(root_id) = root_id {
        let root_id = parse_record_id(root_id)?;
        meada::db::evidences::list_evidences_by_root(db, &root_id)
            .await
            .context("failed to list evidences by root")?
    } else if let Some(parent_id) = parent_id {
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
        bail!("evidences requires case_id, source_id, parent_evidence_id, or root_evidence_id");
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
    let chunks = meada::db::chunks::list_chunks_by_evidence(db, &evidence_id)
        .await
        .context("failed to list chunks")?;
    let mention_records = meada::db::entities::list_mentions_by_evidence(db, &evidence_id)
        .await
        .context("failed to list mentions")?;
    let relations = meada::db::entities::list_relations_by_evidence(db, &evidence_id)
        .await
        .context("failed to list relations")?;

    let mut mentions = Vec::with_capacity(mention_records.len());
    for mention in &mention_records {
        let (entity_type, entity_display_name) = match entity_view_from_id(db, &mention.entity_id).await? {
            Some(view) => (view.entity_type, view.display_name),
            None => ("unknown".to_string(), record_id_to_string(&mention.entity_id)),
        };
        mentions.push(mention_view(mention, &entity_type, &entity_display_name));
    }

    Ok(evidence_detail(
        &evidence,
        artifacts,
        extractor_runs,
        children,
        jobs,
        chunks,
        mentions,
        relations,
        list_evidence_llm_traces(db, &evidence.case_id, &evidence_id).await?,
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

    Ok(job_detail(
        &job,
        events,
        list_job_llm_traces(db, &job.case_id, &job_id).await?,
    ))
    }
    .instrument(span)
    .await
}

pub async fn reprocess_job(db: &DB, id: &str) -> anyhow::Result<JobDetailView> {
    let span = tracing::info_span!("reprocess_job", job_id = %id);
    async {
        let job_id = parse_record_id(id)?;
        meada::db::jobs::reprocess_dead_job(db, &job_id)
            .await
            .context("failed to reprocess job")?;
        get_job_detail(db, id).await
    }
    .instrument(span)
    .await
}

pub async fn reprocess_dead_jobs(
    db: &DB,
    case_id: &str,
    topic: Option<&str>,
) -> anyhow::Result<Vec<JobView>> {
    let span = tracing::info_span!(
        "reprocess_dead_jobs",
        case_id = %case_id,
        topic = ?topic,
    );
    async {
        let case_id = parse_record_id(case_id)?;
        let jobs = meada::db::jobs::reprocess_dead_jobs_by_case(db, &case_id, topic)
            .await
            .context("failed to reprocess dead jobs")?;
        Ok(jobs.iter().map(JobView::from).collect())
    }
    .instrument(span)
    .await
}

pub async fn get_loader_pagination_detail(
    db: &DB,
    id: &str,
) -> anyhow::Result<LoaderPaginationDetailView> {
    let span = tracing::info_span!("get_loader_pagination_detail", loader_pagination_id = %id);
    async {
        let pagination_id = parse_record_id(id)?;
        let pagination = meada::db::loader_paginations::get_loader_pagination(db, &pagination_id)
            .await
            .context("failed to fetch loader pagination")?
            .context("loader pagination not found")?;
        let events =
            meada::db::session_events::list_session_events_by_loader_pagination(db, &pagination_id)
                .await
                .context("failed to list session events")?;

        Ok(loader_pagination_detail(&pagination, events))
    }
    .instrument(span)
    .await
}

pub async fn get_extractor_run_detail(
    db: &DB,
    id: &str,
) -> anyhow::Result<ExtractorRunDetailView> {
    let span = tracing::info_span!("get_extractor_run_detail", extractor_run_id = %id);
    async {
        let extractor_run_id = parse_record_id(id)?;
        let run = meada::db::extractor_runs::get_extractor_run(db, &extractor_run_id)
            .await
            .context("failed to fetch extractor run")?
            .context("extractor run not found")?;
        let events =
            meada::db::session_events::list_session_events_by_extractor_run(db, &extractor_run_id)
                .await
                .context("failed to list session events")?;

        Ok(extractor_run_detail(&run, events))
    }
    .instrument(span)
    .await
}

#[tracing::instrument(skip(db), fields(case_id = ?case_id, evidence_id = ?evidence_id))]
pub async fn list_artifacts(
    db: &DB,
    case_id: Option<&str>,
    evidence_id: Option<&str>,
    root_id: Option<&str>,
) -> anyhow::Result<Vec<ArtifactView>> {
    let artifacts = if let Some(root_id) = root_id {
        let root_id = parse_record_id(root_id)?;
        meada::db::artifacts::list_artifacts_by_root_evidence(db, &root_id)
            .await
            .context("failed to list artifacts by root evidence")?
    } else if let Some(evidence_id) = evidence_id {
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
        bail!("artifacts requires case_id, evidence_id, or root_evidence_id");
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
