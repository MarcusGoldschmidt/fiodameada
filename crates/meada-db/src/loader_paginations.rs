use crate::DB;
use crate::query::{take_one, take_option, take_vec};
use anyhow::Context;
use meada_core::{
    CompleteLoaderPaginationInput, FailLoaderPaginationInput, LoaderPagination,
    LoaderPaginationStatus, RecordLoaderPaginationErrorInput, SkipLoaderPaginationInput,
    StartLoaderPaginationInput, UpsertLoaderPaginationInput,
};
use surrealdb::types::{RecordId, object};
use uuid::Uuid;

#[tracing::instrument(skip(db, input))]
pub async fn upsert_loader_pagination(
    db: &DB,
    input: UpsertLoaderPaginationInput,
) -> anyhow::Result<LoaderPagination> {
    let source = crate::sources::get_source(db, &input.source_id)
        .await?
        .context("source not found")?;
    if source.case_id != input.case_id {
        anyhow::bail!("source does not belong to case");
    }

    let pagination_key = input.pagination.storage_key();
    let pagination_parent_id = input.pagination.parent_id.clone();

    if let Some(existing) = get_loader_pagination_by_key(
        db,
        &input.case_id,
        &input.source_id,
        &pagination_key,
    )
    .await?
    {
        let mut response = db
            .query(
                "UPDATE $id SET
                    loader_run_id = $loader_run_id,
                    pagination = $pagination,
                    pagination_parent_id = $pagination_parent_id,
                    updated_at = time::now()
                RETURN AFTER",
            )
            .bind(object! {
                id: existing.id,
                loader_run_id: input.loader_run_id,
                pagination: input.pagination,
                pagination_parent_id: pagination_parent_id,
            })
            .await
            .context("failed to update loader pagination")?;

        return take_one(&mut response, "loader pagination update returned no record");
    }

    let id = RecordId::new("loader_pagination", Uuid::new_v4().to_string());

    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                source_id = $source_id,
                loader_run_id = $loader_run_id,
                job_id = NONE,
                pagination = $pagination,
                pagination_key = $pagination_key,
                pagination_parent_id = $pagination_parent_id,
                status = $status,
                items_count = 0,
                pages_count = 0,
                metrics_bytes_collected = 0,
                metrics_run_count = 0,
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
            source_id: input.source_id,
            loader_run_id: input.loader_run_id,
            pagination: input.pagination,
            pagination_key: pagination_key,
            pagination_parent_id: pagination_parent_id,
            status: LoaderPaginationStatus::Pending,
        })
        .await
        .context("failed to create loader pagination")?;

    take_one(&mut response, "loader pagination creation returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn start_loader_pagination(
    db: &DB,
    input: StartLoaderPaginationInput,
) -> anyhow::Result<LoaderPagination> {
    let mut response = db
        .query(
            "UPDATE $id SET
                status = $status,
                job_id = $job_id,
                items_count = 0,
                pages_count = 0,
                started_at = time::now(),
                finished_at = NONE,
                error = NONE,
                error_at = NONE,
                metrics_run_count = metrics_run_count + 1,
                updated_at = time::now()
            RETURN AFTER",
        )
        .bind(object! {
            id: input.loader_pagination_id,
            status: LoaderPaginationStatus::Running,
            job_id: input.job_id,
        })
        .await
        .context("failed to start loader pagination")?;

    take_one(&mut response, "loader pagination start returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn complete_loader_pagination(
    db: &DB,
    input: CompleteLoaderPaginationInput,
) -> anyhow::Result<LoaderPagination> {
    let mut response = db
        .query(
            "UPDATE $id SET
                status = $status,
                items_count = $items_count,
                pages_count = $pages_count,
                metrics_bytes_collected = $metrics_bytes_collected,
                metrics_duration_ms = $metrics_duration_ms,
                finished_at = time::now(),
                updated_at = time::now()
            RETURN AFTER",
        )
        .bind(object! {
            id: input.loader_pagination_id,
            status: LoaderPaginationStatus::Completed,
            items_count: input.items_count as i64,
            pages_count: input.pages_count as i64,
            metrics_bytes_collected: input.metrics.bytes_collected as i64,
            metrics_duration_ms: input.metrics.duration_ms as i64,
        })
        .await
        .context("failed to complete loader pagination")?;

    take_one(&mut response, "loader pagination completion returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn fail_loader_pagination(
    db: &DB,
    input: FailLoaderPaginationInput,
) -> anyhow::Result<LoaderPagination> {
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
            id: input.loader_pagination_id,
            status: LoaderPaginationStatus::Failed,
            error: input.error,
        })
        .await
        .context("failed to fail loader pagination")?;

    take_one(&mut response, "loader pagination failure returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn record_loader_pagination_error(
    db: &DB,
    input: RecordLoaderPaginationErrorInput,
) -> anyhow::Result<LoaderPagination> {
    let mut response = db
        .query(
            "UPDATE $id SET
                error = $error,
                error_at = time::now(),
                updated_at = time::now()
            RETURN AFTER",
        )
        .bind(object! {
            id: input.loader_pagination_id,
            error: input.error,
        })
        .await
        .context("failed to record loader pagination error")?;

    take_one(&mut response, "loader pagination error record returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn skip_loader_pagination(
    db: &DB,
    input: SkipLoaderPaginationInput,
) -> anyhow::Result<LoaderPagination> {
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
            id: input.loader_pagination_id,
            status: LoaderPaginationStatus::Skipped,
            error: input.error,
        })
        .await
        .context("failed to skip loader pagination")?;

    take_one(&mut response, "loader pagination skip returned no record")
}

#[tracing::instrument(skip(db))]
pub async fn get_loader_pagination(
    db: &DB,
    id: &RecordId,
) -> anyhow::Result<Option<LoaderPagination>> {
    let mut response = db
        .query("SELECT * FROM $id")
        .bind(object! { id: id.clone() })
        .await
        .context("failed to fetch loader pagination")?;

    take_option(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn get_loader_pagination_by_key(
    db: &DB,
    case_id: &RecordId,
    source_id: &RecordId,
    pagination_key: &str,
) -> anyhow::Result<Option<LoaderPagination>> {
    let mut response = db
        .query(
            "SELECT * FROM loader_pagination
             WHERE case_id = $case_id AND source_id = $source_id AND pagination_key = $pagination_key
             LIMIT 1",
        )
        .bind(object! {
            case_id: case_id.clone(),
            source_id: source_id.clone(),
            pagination_key: pagination_key,
        })
        .await
        .context("failed to fetch loader pagination by key")?;

    let pages = take_vec(&mut response)?;
    Ok(pages.into_iter().next())
}

#[tracing::instrument(skip(db))]
pub async fn list_pending_paginations(
    db: &DB,
    loader_run_id: &RecordId,
) -> anyhow::Result<Vec<LoaderPagination>> {
    let mut response = db
        .query(
            "SELECT * FROM loader_pagination
             WHERE loader_run_id = $loader_run_id AND status = $status",
        )
        .bind(object! {
            loader_run_id: loader_run_id.clone(),
            status: LoaderPaginationStatus::Pending,
        })
        .await
        .context("failed to list pending paginations")?;

    take_vec(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn count_active_loader_paginations(
    db: &DB,
    loader_run_id: &RecordId,
) -> anyhow::Result<u64> {
    let mut response = db
        .query(
            "SELECT count() AS total FROM loader_pagination
             WHERE loader_run_id = $loader_run_id
               AND status IN [$pending, $running]
             GROUP ALL",
        )
        .bind(object! {
            loader_run_id: loader_run_id.clone(),
            pending: LoaderPaginationStatus::Pending,
            running: LoaderPaginationStatus::Running,
        })
        .await
        .context("failed to count active loader paginations")?;

    let total: Option<i64> = response.take((0, "total"))?;

    Ok(total.unwrap_or(0) as u64)
}

#[tracing::instrument(skip(db))]
pub async fn count_failed_loader_paginations(
    db: &DB,
    loader_run_id: &RecordId,
) -> anyhow::Result<u64> {
    let mut response = db
        .query(
            "SELECT count() AS total FROM loader_pagination
             WHERE loader_run_id = $loader_run_id
               AND status = $failed
             GROUP ALL",
        )
        .bind(object! {
            loader_run_id: loader_run_id.clone(),
            failed: LoaderPaginationStatus::Failed,
        })
        .await
        .context("failed to count failed loader paginations")?;

    let total: Option<i64> = response.take((0, "total"))?;

    Ok(total.unwrap_or(0) as u64)
}
