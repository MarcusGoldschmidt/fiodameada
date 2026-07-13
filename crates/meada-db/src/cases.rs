use crate::DB;
use crate::query::{take_one, take_option, take_vec};
use anyhow::Context;
use meada_core::{Case, CreateCaseInput, UpdateCaseInput};
use surrealdb::types::{RecordId, object};
use uuid::Uuid;

#[tracing::instrument(skip(db, input))]
pub async fn create_case(db: &DB, input: CreateCaseInput) -> anyhow::Result<Case> {
    let id = RecordId::new("case", Uuid::new_v4().to_string());

    let mut response = db
        .query(
            "CREATE $id SET
                name = $name,
                description = $description,
                metadata = $metadata,
                created_at = time::now(),
                updated_at = time::now()",
        )
        .bind(object! {
            id: id.clone(),
            name: input.name,
            description: input.description,
            metadata: input.metadata,
        })
        .await
        .context("failed to create case")?;

    take_one(&mut response, "case creation returned no record")
}

#[tracing::instrument(skip(db))]
pub async fn get_case(db: &DB, id: &RecordId) -> anyhow::Result<Option<Case>> {
    let mut response = db
        .query("SELECT * FROM $id")
        .bind(object! { id: id.clone() })
        .await
        .context("failed to fetch case")?;

    take_option(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn get_case_by_name(db: &DB, name: String) -> anyhow::Result<Option<Case>> {
    let mut response = db
        .query("SELECT * FROM case WHERE name = $name")
        .bind(object! { name: name })
        .await
        .context("failed to fetch case")?;

    take_option(&mut response)
}

#[tracing::instrument(skip(db, input))]
pub async fn update_case(db: &DB, id: &RecordId, input: UpdateCaseInput) -> anyhow::Result<Case> {
    let mut response = db
        .query(
            "UPDATE $id SET
                name = IF $name != NONE THEN $name ELSE name END,
                description = IF $description != NONE THEN $description ELSE description END,
                metadata = IF $metadata != NONE THEN $metadata ELSE metadata END,
                updated_at = time::now()
            RETURN AFTER",
        )
        .bind(object! {
            id: id.clone(),
            name: input.name,
            description: input.description,
            metadata: input.metadata,
        })
        .await
        .context("failed to update case")?;

    take_one(&mut response, "case update returned no record")
}

#[tracing::instrument(skip(db))]
pub async fn list_cases(db: &DB) -> anyhow::Result<Vec<Case>> {
    let mut response = db
        .query("SELECT * FROM case ORDER BY created_at ASC")
        .await
        .context("failed to list cases")?;

    take_vec(&mut response)
}
