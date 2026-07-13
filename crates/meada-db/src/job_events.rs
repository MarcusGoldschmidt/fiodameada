use crate::DB;
use anyhow::Context;
use meada_core::{JobEvent, JobEventInput};
use surrealdb::types::{RecordId, object};
use uuid::Uuid;

#[tracing::instrument(skip(db, input))]
pub async fn record_job_event(db: &DB, input: JobEventInput) -> anyhow::Result<JobEvent> {
    let id = RecordId::new("job_event", Uuid::new_v4().to_string());

    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                job_id = $job_id,
                event = $event,
                payload = $payload,
                created_at = time::now()",
        )
        .bind(object! {
            id: id,
            case_id: input.case_id,
            job_id: input.job_id,
            event: input.event,
            payload: input.payload,
        })
        .await
        .context("failed to record job event")?;

    let event: Option<JobEvent> = response.take(0)?;

    event.context("job event creation returned no record")
}

#[tracing::instrument(skip(db))]
pub async fn list_job_events(db: &DB, job_id: &RecordId) -> anyhow::Result<Vec<JobEvent>> {
    let mut response = db
        .query("SELECT * FROM job_event WHERE job_id = $job_id ORDER BY created_at ASC")
        .bind(object! { job_id: job_id.clone() })
        .await
        .context("failed to list job events")?;

    Ok(response.take(0)?)
}
