use crate::DB;
use crate::query::{take_one, take_option, take_vec};
use anyhow::Context;
use meada_core::{
    CancelLoaderRunInput, CompleteLoaderRunInput, FailLoaderRunInput, LoaderRun, LoaderRunStatus,
    StartLoaderRunInput,
};
use surrealdb::types::{RecordId, object};
use uuid::Uuid;

#[tracing::instrument(skip(db, input))]
pub async fn start_loader_run(db: &DB, input: StartLoaderRunInput) -> anyhow::Result<LoaderRun> {
    let source = crate::sources::get_source(db, &input.source_id)
        .await?
        .context("source not found")?;
    if source.case_id != input.case_id {
        anyhow::bail!("source does not belong to case");
    }

    let running = get_running_loader_run(db, &input.source_id).await?;
    if running.is_some() {
        anyhow::bail!("source already has a running loader run");
    }

    let id = RecordId::new("loader_run", Uuid::new_v4().to_string());

    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                source_id = $source_id,
                status = $status,
                started_at = time::now(),
                finished_at = NONE,
                error = NONE,
                error_at = NONE,
                created_at = time::now(),
                updated_at = time::now()",
        )
        .bind(object! {
            id: id.clone(),
            case_id: input.case_id,
            source_id: input.source_id,
            status: LoaderRunStatus::Running,
        })
        .await
        .context("failed to start loader run")?;

    take_one(&mut response, "loader run creation returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn complete_loader_run(
    db: &DB,
    input: CompleteLoaderRunInput,
) -> anyhow::Result<LoaderRun> {
    let mut response = db
        .query(
            "UPDATE $id SET
                status = $status,
                finished_at = time::now(),
                updated_at = time::now()
            RETURN AFTER",
        )
        .bind(object! {
            id: input.loader_run_id,
            status: LoaderRunStatus::Completed,
        })
        .await
        .context("failed to complete loader run")?;

    take_one(&mut response, "loader run completion returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn fail_loader_run(db: &DB, input: FailLoaderRunInput) -> anyhow::Result<LoaderRun> {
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
            id: input.loader_run_id,
            status: LoaderRunStatus::Failed,
            error: input.error,
        })
        .await
        .context("failed to fail loader run")?;

    take_one(&mut response, "loader run failure returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn cancel_loader_run(
    db: &DB,
    input: CancelLoaderRunInput,
) -> anyhow::Result<LoaderRun> {
    let mut response = db
        .query(
            "UPDATE $id SET
                status = $status,
                finished_at = time::now(),
                updated_at = time::now()
            RETURN AFTER",
        )
        .bind(object! {
            id: input.loader_run_id,
            status: LoaderRunStatus::Cancelled,
        })
        .await
        .context("failed to cancel loader run")?;

    take_one(&mut response, "loader run cancellation returned no record")
}

#[tracing::instrument(skip(db))]
pub async fn get_loader_run(db: &DB, id: &RecordId) -> anyhow::Result<Option<LoaderRun>> {
    let mut response = db
        .query("SELECT * FROM $id")
        .bind(object! { id: id.clone() })
        .await
        .context("failed to fetch loader run")?;

    take_option(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn get_running_loader_run(
    db: &DB,
    source_id: &RecordId,
) -> anyhow::Result<Option<LoaderRun>> {
    let mut response = db
        .query(
            "SELECT * FROM loader_run
             WHERE source_id = $source_id AND status = $status
             LIMIT 1",
        )
        .bind(object! {
            source_id: source_id.clone(),
            status: LoaderRunStatus::Running,
        })
        .await
        .context("failed to fetch running loader run")?;

    let runs = take_vec(&mut response)?;
    Ok(runs.into_iter().next())
}

#[tracing::instrument(skip(db))]
pub async fn get_latest_loader_run(
    db: &DB,
    source_id: &RecordId,
) -> anyhow::Result<Option<LoaderRun>> {
    let mut response = db
        .query(
            "SELECT * FROM loader_run
             WHERE source_id = $source_id
             ORDER BY created_at DESC
             LIMIT 1",
        )
        .bind(object! {
            source_id: source_id.clone(),
        })
        .await
        .context("failed to fetch latest loader run")?;

    let runs = take_vec(&mut response)?;
    Ok(runs.into_iter().next())
}
