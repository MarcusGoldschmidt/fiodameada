use meada_core::{
    ChatMessage, ChatMessageMetadata, ChatMessageRole, ChatMessageView, ChatSendResponse,
    LlmCallKind, RetrieveMode,
};
use meada_db::{cases, chat_messages, llm_calls::LlmCallLinks, DB};
use meada_worker::record_id_to_string;
use serde_json::json;
use surrealdb::types::RecordId;

use crate::graph::ask_case_for_chat;
use crate::llm_calls::persist_api_llm_call;

#[derive(Debug, Clone, serde::Deserialize)]
pub struct ChatSendRequest {
    pub query: String,
    #[serde(default = "default_top_k")]
    pub top_k: u32,
    #[serde(default = "default_mode")]
    pub mode: RetrieveMode,
}

fn default_top_k() -> u32 {
    10
}

fn default_mode() -> RetrieveMode {
    RetrieveMode::HybridGraph
}

pub async fn list_chat_messages(
    db: &DB,
    case_id: &RecordId,
) -> anyhow::Result<Vec<ChatMessageView>> {
    ensure_case_exists(db, case_id).await?;
    let messages = chat_messages::list_messages_by_case(db, case_id, None).await?;
    Ok(messages.into_iter().map(chat_message_to_view).collect())
}

pub async fn send_chat_message(
    db: &DB,
    case_id: &RecordId,
    request: ChatSendRequest,
) -> anyhow::Result<ChatSendResponse> {
    ensure_case_exists(db, case_id).await?;

    let query = request.query.trim().to_string();
    if query.is_empty() {
        anyhow::bail!("query must not be empty");
    }

    let prior = chat_messages::list_messages_by_case(db, case_id, None).await?;
    let history = prior
        .iter()
        .filter_map(|message| {
            let role = ChatMessageRole::from_str(&message.role)?;
            Some((role, message.content.clone()))
        })
        .collect::<Vec<_>>();

    let result = ask_case_for_chat(
        db,
        case_id,
        query.clone(),
        request.top_k,
        request.mode,
        &history,
    )
    .await?;

    let user_message = chat_messages::append_message(
        db,
        case_id,
        ChatMessageRole::User.as_str(),
        &query,
        json!({}),
    )
    .await?;

    let mut metadata = ChatMessageMetadata {
        citations: result.answer.citations.clone(),
        tooling: Some(result.tooling),
        llm_trace_id: None,
    };

    let assistant_message = chat_messages::append_message(
        db,
        case_id,
        ChatMessageRole::Assistant.as_str(),
        &result.answer.answer,
        serde_json::to_value(&metadata)?,
    )
    .await?;

    let mut assistant_view = chat_message_to_view(assistant_message.clone());
    if let (Some(call), Some(context)) = (result.llm_call, result.llm_context) {
        let (trace_id, _) = persist_api_llm_call(
            db,
            case_id,
            LlmCallKind::Chat,
            call,
            context,
            LlmCallLinks {
                chat_message_id: Some(assistant_message.id.clone()),
                ..Default::default()
            },
            None,
        )
        .await?;
        metadata.llm_trace_id = Some(trace_id.clone());
        chat_messages::update_message_metadata(
            db,
            &assistant_message.id,
            serde_json::to_value(&metadata)?,
        )
        .await?;
        if let Some(meta) = assistant_view.metadata.as_mut() {
            meta.llm_trace_id = Some(trace_id);
        }
    }

    Ok(ChatSendResponse {
        user_message: chat_message_to_view(user_message),
        assistant_message: assistant_view,
    })
}

pub async fn clear_chat_messages(db: &DB, case_id: &RecordId) -> anyhow::Result<u64> {
    ensure_case_exists(db, case_id).await?;
    chat_messages::clear_messages_by_case(db, case_id).await
}

async fn ensure_case_exists(db: &DB, case_id: &RecordId) -> anyhow::Result<()> {
    if cases::get_case(db, case_id).await?.is_none() {
        anyhow::bail!("case not found");
    }
    Ok(())
}

fn chat_message_to_view(message: ChatMessage) -> ChatMessageView {
    let role = ChatMessageRole::from_str(&message.role).unwrap_or(ChatMessageRole::User);
    let metadata = if message.metadata.is_null() {
        None
    } else {
        serde_json::from_value::<ChatMessageMetadata>(message.metadata.clone())
            .ok()
            .filter(|meta| {
                !meta.citations.is_empty()
                    || meta.tooling.is_some()
                    || meta.llm_trace_id.is_some()
            })
    };

    ChatMessageView {
        id: record_id_to_string(&message.id),
        role,
        content: message.content,
        metadata,
        created_at: message.created_at,
    }
}
