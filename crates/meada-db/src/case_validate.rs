use crate::DB;
use anyhow::Context;
use surrealdb::types::{RecordId, SurrealValue, object};

#[derive(SurrealValue)]
struct CaseIdRow {
    case_id: RecordId,
}

#[tracing::instrument(skip(db))]
pub async fn ensure_record_belongs_to_case(
    db: &DB,
    record_id: &RecordId,
    case_id: &RecordId,
) -> anyhow::Result<()> {
    let mut response = db
        .query("SELECT case_id FROM $id")
        .bind(object! { id: record_id.clone() })
        .await
        .context("failed to fetch record case_id")?;

    let row: Option<CaseIdRow> = response.take(0)?;
    match row {
        Some(r) if r.case_id == *case_id => Ok(()),
        Some(_) => anyhow::bail!("record does not belong to case"),
        None => anyhow::bail!("record not found"),
    }
}

#[tracing::instrument(skip(db))]
pub async fn ensure_case_exists(db: &DB, case_id: &RecordId) -> anyhow::Result<()> {
    crate::cases::get_case(db, case_id)
        .await?
        .context("case not found")?;
    Ok(())
}
