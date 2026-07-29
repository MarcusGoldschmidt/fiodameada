use crate::DB;
use crate::job_events::record_job_event;
use anyhow::Context;
use meada_core::{EnqueueJobInput, Job, JobEventInput, JobEventKind, JobStatus};
use std::time::Duration;
use surrealdb::types::{RecordId, object};
use uuid::Uuid;

#[tracing::instrument(name = "jobs.enqueue_job", skip(db, input), fields(job.topic = %input.topic, job.kind = %input.kind))]
pub async fn enqueue_job(db: &DB, input: EnqueueJobInput) -> anyhow::Result<Job> {
    crate::case_validate::ensure_case_exists(db, &input.case_id).await?;

    let id = RecordId::new("job", Uuid::new_v4().to_string());

    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                topic = $topic,
                kind = $kind,
                status = $status,
                payload = $payload,
                attempts = 0,
                max_attempts = $max_attempts,
                worker_id = NONE,
                leased_until = NONE,
                available_at = time::now(),
                last_error = NONE,
                started_at = NONE,
                duration_ms = NONE,
                created_at = time::now(),
                updated_at = time::now()",
        )
        .bind(object! {
            id: id.clone(),
            case_id: input.case_id,
            topic: input.topic,
            kind: input.kind,
            status: JobStatus::Queued,
            payload: input.payload,
            max_attempts: input.max_attempts,
        })
        .await
        .context("failed to enqueue job")?;

    let job: Option<Job> = response.take(0)?;
    let job = job.context("job creation returned no record")?;

    record_job_event(
        db,
        JobEventInput {
            case_id: job.case_id.clone(),
            job_id: job.id.clone(),
            event: JobEventKind::Queued,
            payload: serde_json::Value::Null,
        },
    )
    .await?;

    Ok(job)
}

#[tracing::instrument(name = "jobs.claim_next_job", skip(db), fields(job.topic = %topic, worker_id = %worker_id))]
pub async fn claim_next_job(
    db: &DB,
    topic: &str,
    worker_id: &str,
    lease: Duration,
) -> anyhow::Result<Option<Job>> {
    claim_next_job_for_topics(db, &[topic], worker_id, lease).await
}

#[tracing::instrument(
    name = "jobs.claim_next_job_for_topics",
    skip(db, topics),
    fields(worker_id = %worker_id, job.topics = ?topics)
)]
pub async fn claim_next_job_for_topics(
    db: &DB,
    topics: &[&str],
    worker_id: &str,
    lease: Duration,
) -> anyhow::Result<Option<Job>> {
    if topics.is_empty() {
        return Ok(None);
    }

    let topic_list: Vec<String> = topics.iter().map(|topic| (*topic).to_string()).collect();

    let mut response = db
        .query(
            "UPDATE (
                SELECT VALUE id FROM job
                WHERE topic IN $topics
                  AND status IN ['Queued', 'Retrying']
                  AND available_at <= time::now()
                ORDER BY created_at ASC
                LIMIT 1
            ) SET
                status = 'Running',
                worker_id = $worker_id,
                leased_until = time::now() + duration::from_millis($lease_ms),
                attempts = attempts + 1,
                started_at = time::now(),
                updated_at = time::now()
            WHERE status IN ['Queued', 'Retrying']
            RETURN AFTER",
        )
        .bind(object! {
            topics: topic_list,
            worker_id: worker_id,
            lease_ms: lease.as_millis() as i64,
        })
        .await
        .context("failed to claim next job for topics")?;

    let claimed: Vec<Job> = response.take(0)?;
    let job = claimed.into_iter().next();

    if let Some(job) = &job {
        record_job_event(
            db,
            JobEventInput {
                case_id: job.case_id.clone(),
                job_id: job.id.clone(),
                event: JobEventKind::Claimed,
                payload: serde_json::json!({ "worker_id": worker_id }),
            },
        )
        .await?;
    }

    Ok(job)
}

#[tracing::instrument(name = "jobs.complete_job", skip(db), fields(job.id = ?job_id))]
pub async fn complete_job(db: &DB, job_id: &RecordId) -> anyhow::Result<()> {
    db.query(
        "UPDATE $id SET
            status = 'Completed',
            worker_id = NONE,
            leased_until = NONE,
            duration_ms = IF started_at != NONE
                THEN duration::millis(time::now() - started_at)
                ELSE NONE
            END,
            updated_at = time::now()",
    )
    .bind(object! { id: job_id.clone() })
    .await
    .context("failed to complete job")?
    .check()?;

    let job = get_job(db, job_id)
        .await?
        .context("job not found")?;

    record_job_event(
        db,
        JobEventInput {
            case_id: job.case_id.clone(),
            job_id: job_id.clone(),
            event: JobEventKind::Completed,
            payload: serde_json::Value::Null,
        },
    )
    .await?;

    Ok(())
}

#[tracing::instrument(name = "jobs.skip_job", skip(db), fields(job.id = ?job_id))]
pub async fn skip_job(db: &DB, job_id: &RecordId, reason: &str) -> anyhow::Result<()> {
    db.query(
        "UPDATE $id SET
            status = 'Skipped',
            worker_id = NONE,
            leased_until = NONE,
            last_error = $reason,
            duration_ms = IF started_at != NONE
                THEN duration::millis(time::now() - started_at)
                ELSE NONE
            END,
            updated_at = time::now()",
    )
    .bind(object! {
        id: job_id.clone(),
        reason: reason,
    })
    .await
    .context("failed to skip job")?
    .check()?;

    let job = get_job(db, job_id)
        .await?
        .context("job not found")?;

    record_job_event(
        db,
        JobEventInput {
            case_id: job.case_id.clone(),
            job_id: job_id.clone(),
            event: JobEventKind::Skipped,
            payload: serde_json::json!({ "reason": reason }),
        },
    )
    .await?;

    Ok(())
}

#[tracing::instrument(name = "jobs.dead_job", skip(db), fields(job.id = ?job_id))]
pub async fn dead_job(db: &DB, job_id: &RecordId, error: &str) -> anyhow::Result<()> {
    db.query(
        "UPDATE $id SET
            status = 'Dead',
            worker_id = NONE,
            leased_until = NONE,
            last_error = $error,
            duration_ms = IF started_at != NONE
                THEN duration::millis(time::now() - started_at)
                ELSE NONE
            END,
            updated_at = time::now()",
    )
    .bind(object! {
        id: job_id.clone(),
        error: error,
    })
    .await
    .context("failed to mark job as dead")?
    .check()?;

    let job = get_job(db, job_id)
        .await?
        .context("job not found")?;

    record_job_event(
        db,
        JobEventInput {
            case_id: job.case_id.clone(),
            job_id: job_id.clone(),
            event: JobEventKind::Dead,
            payload: serde_json::json!({ "error": error }),
        },
    )
    .await?;

    Ok(())
}

#[tracing::instrument(name = "jobs.fail_job", skip(db), fields(job.id = ?job_id))]
pub async fn fail_job(
    db: &DB,
    job_id: &RecordId,
    error: &str,
    retry_after: Option<Duration>,
) -> anyhow::Result<JobStatus> {
    let retry_ms = retry_after.unwrap_or(Duration::ZERO).as_millis() as i64;

    let mut response = db
        .query(
            "UPDATE $id SET
                status = IF attempts >= max_attempts THEN 'Dead' ELSE 'Retrying' END,
                available_at = IF attempts >= max_attempts
                    THEN available_at
                    ELSE time::now() + duration::from_millis($retry_ms)
                END,
                worker_id = NONE,
                leased_until = NONE,
                last_error = $error,
                duration_ms = IF attempts >= max_attempts AND started_at != NONE
                    THEN duration::millis(time::now() - started_at)
                    ELSE duration_ms
                END,
                updated_at = time::now()
            RETURN AFTER",
        )
        .bind(object! {
            id: job_id.clone(),
            error: error,
            retry_ms: retry_ms,
        })
        .await
        .context("failed to mark job as failed")?;

    let updated: Option<Job> = response.take(0)?;
    let job = updated.context("job failure update returned no record")?;

    let event = match job.status {
        JobStatus::Dead => JobEventKind::Dead,
        _ => JobEventKind::RetryScheduled,
    };

    record_job_event(
        db,
        JobEventInput {
            case_id: job.case_id.clone(),
            job_id: job_id.clone(),
            event,
            payload: serde_json::json!({ "error": error }),
        },
    )
    .await?;

    Ok(job.status)
}

#[tracing::instrument(name = "jobs.reprocess_dead_job", skip(db), fields(job.id = ?job_id))]
pub async fn reprocess_dead_job(db: &DB, job_id: &RecordId) -> anyhow::Result<Job> {
    let mut response = db
        .query(
            "UPDATE $id SET
                status = 'Queued',
                attempts = 0,
                worker_id = NONE,
                leased_until = NONE,
                available_at = time::now(),
                last_error = NONE,
                started_at = NONE,
                duration_ms = NONE,
                updated_at = time::now()
            WHERE status = 'Dead'
            RETURN AFTER",
        )
        .bind(object! { id: job_id.clone() })
        .await
        .context("failed to reprocess dead job")?;

    let updated: Vec<Job> = response.take(0)?;
    let job = updated
        .into_iter()
        .next()
        .context("job not found or not dead")?;

    record_job_event(
        db,
        JobEventInput {
            case_id: job.case_id.clone(),
            job_id: job_id.clone(),
            event: JobEventKind::Requeued,
            payload: serde_json::Value::Null,
        },
    )
    .await?;

    Ok(job)
}

#[tracing::instrument(
    name = "jobs.reprocess_dead_jobs_by_case",
    skip(db),
    fields(case_id = ?case_id, topic = ?topic)
)]
pub async fn reprocess_dead_jobs_by_case(
    db: &DB,
    case_id: &RecordId,
    topic: Option<&str>,
) -> anyhow::Result<Vec<Job>> {
    let mut response = match topic {
        Some(topic) => {
            db.query(
                "UPDATE job SET
                    status = 'Queued',
                    attempts = 0,
                    worker_id = NONE,
                    leased_until = NONE,
                    available_at = time::now(),
                    last_error = NONE,
                    started_at = NONE,
                    duration_ms = NONE,
                    updated_at = time::now()
                WHERE case_id = $case_id AND topic = $topic AND status = 'Dead'
                RETURN AFTER",
            )
            .bind(object! {
                case_id: case_id.clone(),
                topic: topic,
            })
            .await
        }
        None => {
            db.query(
                "UPDATE job SET
                    status = 'Queued',
                    attempts = 0,
                    worker_id = NONE,
                    leased_until = NONE,
                    available_at = time::now(),
                    last_error = NONE,
                    started_at = NONE,
                    duration_ms = NONE,
                    updated_at = time::now()
                WHERE case_id = $case_id AND status = 'Dead'
                RETURN AFTER",
            )
            .bind(object! { case_id: case_id.clone() })
            .await
        }
    }
    .context("failed to reprocess dead jobs by case")?;

    let jobs: Vec<Job> = response.take(0)?;

    for job in &jobs {
        record_job_event(
            db,
            JobEventInput {
                case_id: job.case_id.clone(),
                job_id: job.id.clone(),
                event: JobEventKind::Requeued,
                payload: serde_json::Value::Null,
            },
        )
        .await?;
    }

    Ok(jobs)
}

#[tracing::instrument(name = "jobs.recover_expired_leases", level = "debug", skip(db))]
pub async fn recover_expired_leases(db: &DB) -> anyhow::Result<u64> {
    let mut response = db
        .query(
            "UPDATE job SET
                status = 'Retrying',
                worker_id = NONE,
                leased_until = NONE,
                updated_at = time::now()
            WHERE status = 'Running'
              AND leased_until != NONE
              AND leased_until < time::now()
            RETURN AFTER",
        )
        .await
        .context("failed to recover expired leases")?;

    let recovered: Vec<Job> = response.take(0)?;

    for job in &recovered {
        record_job_event(
            db,
            JobEventInput {
                case_id: job.case_id.clone(),
                job_id: job.id.clone(),
                event: JobEventKind::LeaseExpired,
                payload: serde_json::Value::Null,
            },
        )
        .await?;
    }

    Ok(recovered.len() as u64)
}

#[tracing::instrument(name = "jobs.get_job", skip(db), fields(job.id = ?job_id))]
pub async fn get_job(db: &DB, job_id: &RecordId) -> anyhow::Result<Option<Job>> {
    let mut response = db
        .query("SELECT * FROM $id")
        .bind(object! { id: job_id.clone() })
        .await
        .context("failed to fetch job")?;

    Ok(response.take(0)?)
}

#[derive(Debug, Clone)]
pub struct ListJobsFilter<'a> {
    pub case_id: &'a RecordId,
    pub topic: Option<&'a str>,
    pub status: Option<JobStatus>,
    pub limit: Option<u32>,
}

#[tracing::instrument(name = "jobs.list_jobs_by_case", skip(db, filter))]
pub async fn list_jobs_by_case(
    db: &DB,
    filter: ListJobsFilter<'_>,
) -> anyhow::Result<Vec<Job>> {
    let limit = filter.limit.unwrap_or(500);

    let mut response = match (filter.topic, filter.status.as_ref()) {
        (Some(topic), Some(status)) => {
            db.query(
                "SELECT * FROM job
                 WHERE case_id = $case_id AND topic = $topic AND status = $status
                 ORDER BY created_at DESC
                 LIMIT $limit",
            )
            .bind(object! {
                case_id: filter.case_id.clone(),
                topic: topic,
                status: status.clone(),
                limit: limit,
            })
            .await
        }
        (Some(topic), None) => {
            db.query(
                "SELECT * FROM job
                 WHERE case_id = $case_id AND topic = $topic
                 ORDER BY created_at DESC
                 LIMIT $limit",
            )
            .bind(object! {
                case_id: filter.case_id.clone(),
                topic: topic,
                limit: limit,
            })
            .await
        }
        (None, Some(status)) => {
            db.query(
                "SELECT * FROM job
                 WHERE case_id = $case_id AND status = $status
                 ORDER BY created_at DESC
                 LIMIT $limit",
            )
            .bind(object! {
                case_id: filter.case_id.clone(),
                status: status.clone(),
                limit: limit,
            })
            .await
        }
        (None, None) => {
            db.query(
                "SELECT * FROM job
                 WHERE case_id = $case_id
                 ORDER BY created_at DESC
                 LIMIT $limit",
            )
            .bind(object! {
                case_id: filter.case_id.clone(),
                limit: limit,
            })
            .await
        }
    }
    .context("failed to list jobs by case")?;

    let jobs: Vec<Job> = response.take(0)?;
    Ok(jobs)
}

#[tracing::instrument(name = "jobs.count_by_status", skip(db))]
pub async fn count_by_status(db: &DB, status: JobStatus) -> anyhow::Result<i64> {
    let mut response = db
        .query("SELECT count() AS total FROM job WHERE status = $status GROUP ALL")
        .bind(object! { status: status })
        .await
        .context("failed to count jobs by status")?;

    let total: Option<i64> = response.take((0, "total"))?;

    Ok(total.unwrap_or(0))
}
