use crate::DB;
use crate::query::{take_one, take_option, take_vec};
use anyhow::Context;
use meada_core::{
    CompleteExtractorRunInput, ExtractorRun, ExtractorRunStatus, FailExtractorRunInput,
    RecordExtractorRunErrorInput, SkipExtractorRunInput, StartExtractorRunInput,
    UpsertExtractorRunInput,
};
use surrealdb::types::{RecordId, object};
use uuid::Uuid;

#[tracing::instrument(skip(db, input))]
pub async fn upsert_extractor_run(
    db: &DB,
    input: UpsertExtractorRunInput,
) -> anyhow::Result<ExtractorRun> {
    let evidence = crate::evidences::get_evidence(db, &input.evidence_id)
        .await?
        .context("evidence not found")?;
    if evidence.case_id != input.case_id {
        anyhow::bail!("evidence does not belong to case");
    }

    let extractor_kind = input.extractor_kind.as_str().to_string();

    if let Some(existing) = get_extractor_run_by_key(
        db,
        &input.case_id,
        &input.evidence_id,
        &extractor_kind,
    )
    .await?
    {
        let mut response = db
            .query(
                "UPDATE $id SET
                    status = $status,
                    job_id = NONE,
                    artifacts_count = 0,
                    metrics_duration_ms = 0,
                    started_at = NONE,
                    finished_at = NONE,
                    error = NONE,
                    error_at = NONE,
                    updated_at = time::now()
                RETURN AFTER",
            )
            .bind(object! {
                id: existing.id,
                status: ExtractorRunStatus::Pending,
            })
            .await
            .context("failed to reset extractor run")?;

        return take_one(&mut response, "extractor run reset returned no record");
    }

    let id = RecordId::new("extractor_run", Uuid::new_v4().to_string());

    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                evidence_id = $evidence_id,
                extractor_kind = $extractor_kind,
                job_id = NONE,
                status = $status,
                artifacts_count = 0,
                metrics_duration_ms = 0,
                started_at = NONE,
                finished_at = NONE,
                error = NONE,
                error_at = NONE,
                created_at = time::now(),
                updated_at = time::now()",
        )
        .bind(object! {
            id: id.clone(),
            case_id: input.case_id,
            evidence_id: input.evidence_id,
            extractor_kind: extractor_kind,
            status: ExtractorRunStatus::Pending,
        })
        .await
        .context("failed to create extractor run")?;

    take_one(&mut response, "extractor run creation returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn start_extractor_run(
    db: &DB,
    input: StartExtractorRunInput,
) -> anyhow::Result<ExtractorRun> {
    let mut response = db
        .query(
            "UPDATE $id SET
                status = $status,
                job_id = $job_id,
                started_at = time::now(),
                finished_at = NONE,
                error = NONE,
                error_at = NONE,
                updated_at = time::now()
            RETURN AFTER",
        )
        .bind(object! {
            id: input.extractor_run_id,
            status: ExtractorRunStatus::Running,
            job_id: input.job_id,
        })
        .await
        .context("failed to start extractor run")?;

    take_one(&mut response, "extractor run start returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn complete_extractor_run(
    db: &DB,
    input: CompleteExtractorRunInput,
) -> anyhow::Result<ExtractorRun> {
    let mut response = db
        .query(
            "UPDATE $id SET
                status = $status,
                artifacts_count = $artifacts_count,
                metrics_duration_ms = $metrics_duration_ms,
                finished_at = time::now(),
                updated_at = time::now()
            RETURN AFTER",
        )
        .bind(object! {
            id: input.extractor_run_id,
            status: ExtractorRunStatus::Completed,
            artifacts_count: input.artifacts_count as i64,
            metrics_duration_ms: input.duration_ms as i64,
        })
        .await
        .context("failed to complete extractor run")?;

    take_one(&mut response, "extractor run completion returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn fail_extractor_run(
    db: &DB,
    input: FailExtractorRunInput,
) -> anyhow::Result<ExtractorRun> {
    let mut response = db
        .query(
            "UPDATE $id SET
                status = $status,
                error = $error,
                error_at = time::now(),
                finished_at = time::now(),
                updated_at = time::now()
            RETURN AFTER",
        )
        .bind(object! {
            id: input.extractor_run_id,
            status: ExtractorRunStatus::Failed,
            error: input.error,
        })
        .await
        .context("failed to fail extractor run")?;

    take_one(&mut response, "extractor run failure returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn record_extractor_run_error(
    db: &DB,
    input: RecordExtractorRunErrorInput,
) -> anyhow::Result<ExtractorRun> {
    let mut response = db
        .query(
            "UPDATE $id SET
                error = $error,
                error_at = time::now(),
                updated_at = time::now()
            RETURN AFTER",
        )
        .bind(object! {
            id: input.extractor_run_id,
            error: input.error,
        })
        .await
        .context("failed to record extractor run error")?;

    take_one(&mut response, "extractor run error record returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn skip_extractor_run(
    db: &DB,
    input: SkipExtractorRunInput,
) -> anyhow::Result<ExtractorRun> {
    let mut response = db
        .query(
            "UPDATE $id SET
                status = $status,
                error = $error,
                error_at = time::now(),
                finished_at = time::now(),
                updated_at = time::now()
            RETURN AFTER",
        )
        .bind(object! {
            id: input.extractor_run_id,
            status: ExtractorRunStatus::Skipped,
            error: input.error,
        })
        .await
        .context("failed to skip extractor run")?;

    take_one(&mut response, "extractor run skip returned no record")
}

#[tracing::instrument(skip(db))]
pub async fn get_extractor_run(
    db: &DB,
    id: &RecordId,
) -> anyhow::Result<Option<ExtractorRun>> {
    let mut response = db
        .query("SELECT * FROM $id")
        .bind(object! { id: id.clone() })
        .await
        .context("failed to fetch extractor run")?;

    take_option(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn get_extractor_run_by_key(
    db: &DB,
    case_id: &RecordId,
    evidence_id: &RecordId,
    extractor_kind: &str,
) -> anyhow::Result<Option<ExtractorRun>> {
    let mut response = db
        .query(
            "SELECT * FROM extractor_run
             WHERE case_id = $case_id AND evidence_id = $evidence_id AND extractor_kind = $extractor_kind
             LIMIT 1",
        )
        .bind(object! {
            case_id: case_id.clone(),
            evidence_id: evidence_id.clone(),
            extractor_kind: extractor_kind,
        })
        .await
        .context("failed to fetch extractor run by key")?;

    let runs = take_vec(&mut response)?;
    Ok(runs.into_iter().next())
}

#[tracing::instrument(skip(db))]
pub async fn list_extractor_runs_by_evidence(
    db: &DB,
    evidence_id: &RecordId,
) -> anyhow::Result<Vec<ExtractorRun>> {
    let mut response = db
        .query("SELECT * FROM extractor_run WHERE evidence_id = $evidence_id")
        .bind(object! {
            evidence_id: evidence_id.clone(),
        })
        .await
        .context("failed to list extractor runs by evidence")?;

    take_vec(&mut response)
}
