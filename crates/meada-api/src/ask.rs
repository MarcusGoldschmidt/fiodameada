use meada_core::RetrieveMode;
use meada_db::DB;
use surrealdb::types::RecordId;

use crate::graph::ask_case_with_graph;

#[derive(Debug, Clone, serde::Deserialize)]
pub struct AskRequest {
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
    RetrieveMode::Hybrid
}

pub async fn ask_case(db: &DB, case_id: &RecordId, request: AskRequest) -> anyhow::Result<meada_core::RagAnswerView> {
    ask_case_with_graph(db, case_id, request.query, request.top_k, request.mode).await
}
