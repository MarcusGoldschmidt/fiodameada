use crate::DB;
use crate::query::{take_one, take_vec};
use anyhow::Context;
use meada_core::ChatMessage;
use serde_json::Value;
use surrealdb::types::{RecordId, object};
use uuid::Uuid;

#[tracing::instrument(skip(db))]
pub async fn list_messages_by_case(
    db: &DB,
    case_id: &RecordId,
    limit: Option<u32>,
) -> anyhow::Result<Vec<ChatMessage>> {
    let limit = limit.unwrap_or(500);
    let mut response = db
        .query(
            "SELECT * FROM chat_message
             WHERE case_id = $case_id
             ORDER BY created_at ASC
             LIMIT $limit",
        )
        .bind(object! {
            case_id: case_id.clone(),
            limit: limit,
        })
        .await
        .context("failed to list chat messages")?;

    take_vec(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn append_message(
    db: &DB,
    case_id: &RecordId,
    role: &str,
    content: &str,
    metadata: Value,
) -> anyhow::Result<ChatMessage> {
    let id = RecordId::new("chat_message", Uuid::new_v4().to_string());

    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                role = $role,
                content = $content,
                metadata = $metadata,
                created_at = time::now()",
        )
        .bind(object! {
            id: id.clone(),
            case_id: case_id.clone(),
            role: role,
            content: content,
            metadata: metadata,
        })
        .await
        .context("failed to append chat message")?;

    take_one(&mut response, "chat message creation returned no record")
}

#[tracing::instrument(skip(db))]
pub async fn update_message_metadata(
    db: &DB,
    message_id: &RecordId,
    metadata: Value,
) -> anyhow::Result<ChatMessage> {
    let mut response = db
        .query(
            "UPDATE $id SET metadata = $metadata RETURN AFTER",
        )
        .bind(object! {
            id: message_id.clone(),
            metadata: metadata,
        })
        .await
        .context("failed to update chat message metadata")?;

    take_one(&mut response, "chat message update returned no record")
}

#[tracing::instrument(skip(db))]
pub async fn clear_messages_by_case(db: &DB, case_id: &RecordId) -> anyhow::Result<u64> {
    let mut response = db
        .query("DELETE chat_message WHERE case_id = $case_id")
        .bind(object! { case_id: case_id.clone() })
        .await
        .context("failed to clear chat messages")?;

    let deleted: Option<Vec<ChatMessage>> = response.take(0)?;
    Ok(deleted.map(|rows| rows.len() as u64).unwrap_or(0))
}
