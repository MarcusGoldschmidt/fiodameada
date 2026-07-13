use crate::DB;
use crate::query::{take_one, take_option, take_vec};
use anyhow::Context;
use meada_core::{CreateSourceInput, Source, UpdateSourceInput};
use surrealdb::types::{RecordId, object};
use uuid::Uuid;

#[tracing::instrument(skip(db, input))]
pub async fn create_source(db: &DB, input: CreateSourceInput) -> anyhow::Result<Source> {
    crate::cases::get_case(db, &input.case_id)
        .await?
        .context("case not found")?;

    let id = RecordId::new("source", Uuid::new_v4().to_string());

    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                name = $name,
                config = $config,
                enabled = $enabled,
                schedule = $schedule,
                created_at = time::now(),
                updated_at = time::now()",
        )
        .bind(object! {
            id: id.clone(),
            case_id: input.case_id,
            name: input.name,
            config: input.config,
            enabled: input.enabled,
            schedule: input.schedule,
        })
        .await
        .context("failed to create source")?;

    take_one(&mut response, "source creation returned no record")
}

#[tracing::instrument(skip(db))]
pub async fn get_source(db: &DB, id: &RecordId) -> anyhow::Result<Option<Source>> {
    let mut response = db
        .query("SELECT * FROM $id")
        .bind(object! { id: id.clone() })
        .await
        .context("failed to fetch source")?;

    take_option(&mut response)
}

#[tracing::instrument(skip(db, input))]
pub async fn update_source(
    db: &DB,
    id: &RecordId,
    input: UpdateSourceInput,
) -> anyhow::Result<Source> {
    let mut response = db
        .query(
            "UPDATE $id SET
                name = IF $name != NONE THEN $name ELSE name END,
                config = IF $config != NONE THEN $config ELSE config END,
                enabled = IF $enabled != NONE THEN $enabled ELSE enabled END,
                schedule = IF $schedule != NONE THEN $schedule ELSE schedule END,
                updated_at = time::now()
            RETURN AFTER",
        )
        .bind(object! {
            id: id.clone(),
            name: input.name,
            config: input.config,
            enabled: input.enabled,
            schedule: input.schedule,
        })
        .await
        .context("failed to update source")?;

    take_one(&mut response, "source update returned no record")
}

#[tracing::instrument(skip(db))]
pub async fn list_sources(db: &DB) -> anyhow::Result<Vec<Source>> {
    let mut response = db
        .query("SELECT * FROM source ORDER BY created_at ASC")
        .await
        .context("failed to list sources")?;

    take_vec(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn list_sources_by_case(db: &DB, case_id: &RecordId) -> anyhow::Result<Vec<Source>> {
    let mut response = db
        .query("SELECT * FROM source WHERE case_id = $case_id ORDER BY created_at ASC")
        .bind(object! { case_id: case_id.clone() })
        .await
        .context("failed to list sources by case")?;

    take_vec(&mut response)
}
