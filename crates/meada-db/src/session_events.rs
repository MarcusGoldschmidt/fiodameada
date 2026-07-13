use crate::DB;
use anyhow::Context;
use meada_core::{SessionEventInput, SessionEventRecord};
use surrealdb::types::{RecordId, object};
use uuid::Uuid;

#[tracing::instrument(skip(db, inputs))]
pub async fn record_session_events(
    db: &DB,
    inputs: Vec<SessionEventInput>,
) -> anyhow::Result<Vec<SessionEventRecord>> {
    let mut records = Vec::with_capacity(inputs.len());

    for input in inputs {
        let id = RecordId::new("session_event", Uuid::new_v4().to_string());

        let mut response = db
            .query(
                "CREATE $id SET
                    case_id = $case_id,
                    loader_pagination_id = $loader_pagination_id,
                    extractor_run_id = $extractor_run_id,
                    level = $level,
                    message = $message,
                    properties = $properties,
                    created_at = $created_at",
            )
            .bind(object! {
                id: id,
                case_id: input.case_id,
                loader_pagination_id: input.loader_pagination_id,
                extractor_run_id: input.extractor_run_id,
                level: input.level,
                message: input.message,
                properties: input.properties,
                created_at: input.created_at,
            })
            .await
            .context("failed to record session event")?;

        let record: Option<SessionEventRecord> = response.take(0)?;
        records.push(record.context("session event creation returned no record")?);
    }

    Ok(records)
}

#[tracing::instrument(skip(db))]
pub async fn list_session_events_by_loader_pagination(
    db: &DB,
    loader_pagination_id: &RecordId,
) -> anyhow::Result<Vec<SessionEventRecord>> {
    let mut response = db
        .query(
            "SELECT * FROM session_event
             WHERE loader_pagination_id = $loader_pagination_id
             ORDER BY created_at ASC",
        )
        .bind(object! { loader_pagination_id: loader_pagination_id.clone() })
        .await
        .context("failed to list session events by loader pagination")?;

    Ok(response.take(0)?)
}

#[tracing::instrument(skip(db))]
pub async fn list_session_events_by_extractor_run(
    db: &DB,
    extractor_run_id: &RecordId,
) -> anyhow::Result<Vec<SessionEventRecord>> {
    let mut response = db
        .query(
            "SELECT * FROM session_event
             WHERE extractor_run_id = $extractor_run_id
             ORDER BY created_at ASC",
        )
        .bind(object! { extractor_run_id: extractor_run_id.clone() })
        .await
        .context("failed to list session events by extractor run")?;

    Ok(response.take(0)?)
}
