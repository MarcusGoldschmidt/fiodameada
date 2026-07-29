use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use meada_api::{
    ask_case, case_status, clear_chat_messages, content_disposition, get_artifact, get_case,
    get_entity_detail, get_evidence_detail, get_extractor_run_detail, get_job_detail,
    get_llm_call, get_llm_trace, get_loader_pagination_detail, get_source, get_subgraph,
    list_artifacts, list_cases, list_case_llm_calls, list_case_llm_traces, list_chat_messages,
    list_communities, list_entities, list_evidences, list_jobs, list_relations, list_sources,
    open_evidence_content, parse_entity_id, reprocess_dead_jobs, reprocess_job, retrieve_chunks,
    search_evidences, send_chat_message, to_chunk_hit_views, to_graph_context_views,
};
use meada_core::{ListRelationsFilter, LlmCallFilter, LlmTraceFilter, RetrieveRequest};
use meada_worker::parse_record_id;
use serde::Serialize;
use serde_json::json;
use tokio_util::io::ReaderStream;

use crate::state::AppState;

#[derive(Debug, Serialize)]
struct ErrorResponse {
    error: String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/cases", get(cases))
        .route("/api/v1/cases/{id}", get(case_by_id))
        .route("/api/v1/cases/{id}/status", get(case_status_handler))
        .route("/api/v1/sources", get(sources))
        .route("/api/v1/sources/{id}", get(source_by_id))
        .route("/api/v1/evidences", get(evidences))
        .route("/api/v1/evidences/{id}", get(evidence_by_id))
        .route("/api/v1/evidences/{id}/content", get(evidence_content))
        .route("/api/v1/artifacts", get(artifacts))
        .route("/api/v1/artifacts/{id}", get(artifact_by_id))
        .route("/api/v1/jobs", get(jobs))
        .route("/api/v1/jobs/{id}", get(job_by_id))
        .route("/api/v1/jobs/{id}/reprocess", post(job_reprocess))
        .route(
            "/api/v1/cases/{id}/jobs/reprocess-dead",
            post(case_reprocess_dead_jobs),
        )
        .route(
            "/api/v1/loader-paginations/{id}",
            get(loader_pagination_by_id),
        )
        .route("/api/v1/extractor-runs/{id}", get(extractor_run_by_id))
        .route("/api/v1/search", get(search))
        .route("/api/v1/cases/{id}/retrieve", post(retrieve))
        .route("/api/v1/cases/{id}/ask", post(ask))
        .route(
            "/api/v1/cases/{id}/chat/messages",
            get(chat_messages).post(chat_send).delete(chat_clear),
        )
        .route("/api/v1/cases/{id}/entities", get(case_entities))
        .route("/api/v1/cases/{id}/entities/{eid}", get(case_entity_by_id))
        .route("/api/v1/cases/{id}/relations", get(case_relations))
        .route("/api/v1/cases/{id}/graph/subgraph", get(case_subgraph))
        .route("/api/v1/cases/{id}/communities", get(case_communities))
        .route("/api/v1/cases/{id}/llm-calls", get(case_llm_calls))
        .route("/api/v1/cases/{id}/llm-traces", get(case_llm_traces))
        .route("/api/v1/llm-calls/{id}", get(llm_call_by_id))
        .route("/api/v1/llm-traces/{trace_id}", get(llm_trace_by_id))
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok" }))
}

async fn cases(State(state): State<AppState>) -> Result<Json<serde_json::Value>, ApiError> {
    let views = list_cases(&state.db).await.map_err(ApiError::internal)?;
    Ok(Json(serde_json::to_value(views).unwrap()))
}

async fn case_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let view = get_case(&state.db, &id)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("case not found"))?;
    Ok(Json(serde_json::to_value(view).unwrap()))
}

async fn case_status_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let case_id = parse_record_id(&id).map_err(|err| ApiError::bad_request(err.to_string()))?;
    let status = case_status(&state.db, &case_id)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(serde_json::to_value(status).unwrap()))
}

#[derive(Debug, serde::Deserialize)]
struct SourcesQuery {
    case_id: Option<String>,
}

async fn sources(
    State(state): State<AppState>,
    Query(query): Query<SourcesQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let views = list_sources(&state.db, query.case_id.as_deref())
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(serde_json::to_value(views).unwrap()))
}

async fn source_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let view = get_source(&state.db, &id)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("source not found"))?;
    Ok(Json(serde_json::to_value(view).unwrap()))
}

#[derive(Debug, serde::Deserialize)]
struct EvidencesQuery {
    case_id: Option<String>,
    source_id: Option<String>,
    parent_evidence_id: Option<String>,
    root_evidence_id: Option<String>,
    roots_only: Option<bool>,
    limit: Option<u32>,
    offset: Option<u32>,
}

async fn evidences(
    State(state): State<AppState>,
    Query(query): Query<EvidencesQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let views = list_evidences(
        &state.db,
        query.case_id.as_deref(),
        query.source_id.as_deref(),
        query.parent_evidence_id.as_deref(),
        query.root_evidence_id.as_deref(),
        query.roots_only.unwrap_or(false),
        query.limit,
        query.offset,
    )
    .await
    .map_err(|err| {
        let message = err.to_string();
        if message.contains("requires") || message.contains("limit must be") {
            ApiError::bad_request(message)
        } else {
            ApiError::internal(err)
        }
    })?;
    Ok(Json(serde_json::to_value(views).unwrap()))
}

async fn evidence_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let view = get_evidence_detail(&state.db, &id).await.map_err(|err| {
        if err.to_string().contains("not found") {
            ApiError::not_found(err.to_string())
        } else {
            ApiError::internal(err)
        }
    })?;
    Ok(Json(serde_json::to_value(view).unwrap()))
}

#[derive(Debug, serde::Deserialize)]
struct EvidenceContentQuery {
    download: Option<String>,
}

fn parse_download_flag(value: Option<&str>) -> bool {
    matches!(value, Some("1") | Some("true") | Some("yes"))
}

async fn evidence_content(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<EvidenceContentQuery>,
) -> Result<Response, ApiError> {
    let meta = open_evidence_content(&state.db, state.storage.as_ref(), &id)
        .await
        .map_err(|err| {
            let message = err.to_string();
            if message.contains("not found") || message.contains("no accessible content") {
                ApiError::not_found(message)
            } else {
                ApiError::internal(err)
            }
        })?;

    let download = parse_download_flag(query.download.as_deref());
    let disposition = content_disposition(&meta.filename, download);
    let stream = ReaderStream::new(meta.reader);
    let body = Body::from_stream(stream);

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, meta.content_type),
            (header::CONTENT_DISPOSITION, disposition),
        ],
        body,
    )
        .into_response())
}

#[derive(Debug, serde::Deserialize)]
struct ArtifactsQuery {
    case_id: Option<String>,
    evidence_id: Option<String>,
    root_evidence_id: Option<String>,
}

async fn artifacts(
    State(state): State<AppState>,
    Query(query): Query<ArtifactsQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let views = list_artifacts(
        &state.db,
        query.case_id.as_deref(),
        query.evidence_id.as_deref(),
        query.root_evidence_id.as_deref(),
    )
    .await
    .map_err(|err| {
        let message = err.to_string();
        if message.contains("requires") {
            ApiError::bad_request(message)
        } else {
            ApiError::internal(err)
        }
    })?;
    Ok(Json(serde_json::to_value(views).unwrap()))
}

async fn artifact_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let view = get_artifact(&state.db, &id).await.map_err(|err| {
        if err.to_string().contains("not found") {
            ApiError::not_found(err.to_string())
        } else {
            ApiError::internal(err)
        }
    })?;
    Ok(Json(serde_json::to_value(view).unwrap()))
}

#[derive(Debug, serde::Deserialize)]
struct JobsQuery {
    case_id: String,
    topic: Option<String>,
    status: Option<String>,
}

async fn jobs(
    State(state): State<AppState>,
    Query(query): Query<JobsQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let views = list_jobs(
        &state.db,
        &query.case_id,
        query.topic.as_deref(),
        query.status.as_deref(),
    )
    .await
    .map_err(ApiError::internal)?;
    Ok(Json(serde_json::to_value(views).unwrap()))
}

async fn job_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let view = get_job_detail(&state.db, &id).await.map_err(|err| {
        if err.to_string().contains("not found") {
            ApiError::not_found(err.to_string())
        } else {
            ApiError::internal(err)
        }
    })?;
    Ok(Json(serde_json::to_value(view).unwrap()))
}

async fn job_reprocess(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let view = reprocess_job(&state.db, &id).await.map_err(job_api_error)?;
    Ok(Json(serde_json::to_value(view).unwrap()))
}

#[derive(Debug, serde::Deserialize)]
struct ReprocessDeadJobsQuery {
    topic: Option<String>,
}

async fn case_reprocess_dead_jobs(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<ReprocessDeadJobsQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let views = reprocess_dead_jobs(&state.db, &id, query.topic.as_deref())
        .await
        .map_err(job_api_error)?;
    Ok(Json(json!({
        "jobs": views,
        "count": views.len(),
    })))
}

fn job_api_error(err: anyhow::Error) -> ApiError {
    let message = err.to_string();
    if message.contains("not found") || message.contains("not dead") {
        if message.contains("not found") {
            ApiError::not_found(message)
        } else {
            ApiError::bad_request(message)
        }
    } else {
        ApiError::internal(err)
    }
}

async fn loader_pagination_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let view = get_loader_pagination_detail(&state.db, &id)
        .await
        .map_err(|err| {
            if err.to_string().contains("not found") {
                ApiError::not_found(err.to_string())
            } else {
                ApiError::internal(err)
            }
        })?;
    Ok(Json(serde_json::to_value(view).unwrap()))
}

async fn extractor_run_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let view = get_extractor_run_detail(&state.db, &id)
        .await
        .map_err(|err| {
            if err.to_string().contains("not found") {
                ApiError::not_found(err.to_string())
            } else {
                ApiError::internal(err)
            }
        })?;
    Ok(Json(serde_json::to_value(view).unwrap()))
}

#[derive(Debug, serde::Deserialize)]
struct SearchQuery {
    case_id: String,
    q: String,
    limit: Option<u32>,
    offset: Option<u32>,
}

async fn search(
    State(state): State<AppState>,
    Query(query): Query<SearchQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let views = search_evidences(
        &state.db,
        Some(state.storage.as_ref()),
        &query.case_id,
        &query.q,
        query.limit,
        query.offset,
    )
    .await
    .map_err(|err| {
        let message = err.to_string();
        if message.contains("must be") {
            ApiError::bad_request(message)
        } else {
            ApiError::internal(err)
        }
    })?;
    Ok(Json(serde_json::to_value(views).unwrap()))
}

async fn retrieve(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(request): Json<RetrieveRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let case_id = parse_record_id(&id).map_err(|err| ApiError::bad_request(err.to_string()))?;
    let response = retrieve_chunks(&state.db, &case_id, request)
        .await
        .map_err(|err| {
            let message = err.to_string();
            if message.contains("disabled") {
                ApiError::bad_request(message)
            } else {
                ApiError::internal(err)
            }
        })?;
    Ok(Json(serde_json::json!({
        "hits": to_chunk_hit_views(response.clone()),
        "graph_context": to_graph_context_views(&response),
    })))
}

#[derive(Debug, serde::Deserialize)]
struct EntitiesQuery {
    entity_type: Option<String>,
}

async fn case_entities(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<EntitiesQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let case_id = parse_record_id(&id).map_err(|err| ApiError::bad_request(err.to_string()))?;
    let views = list_entities(&state.db, &case_id, query.entity_type.as_deref())
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(serde_json::to_value(views).unwrap()))
}

async fn case_entity_by_id(
    State(state): State<AppState>,
    Path((id, eid)): Path<(String, String)>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let _case_id = parse_record_id(&id).map_err(|err| ApiError::bad_request(err.to_string()))?;
    let entity_id = parse_entity_id(&eid).map_err(|err| ApiError::bad_request(err.to_string()))?;
    let view = get_entity_detail(&state.db, &entity_id)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("entity not found"))?;
    Ok(Json(serde_json::to_value(view).unwrap()))
}

#[derive(Debug, serde::Deserialize)]
struct RelationsQuery {
    kind: Option<String>,
    review_status: Option<String>,
}

async fn case_relations(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<RelationsQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let case_id = parse_record_id(&id).map_err(|err| ApiError::bad_request(err.to_string()))?;
    let filter = ListRelationsFilter {
        kind: query
            .kind
            .and_then(|value| serde_json::from_value(json!(value)).ok()),
        review_status: query
            .review_status
            .and_then(|value| serde_json::from_value(json!(value)).ok()),
    };
    let views = list_relations(&state.db, &case_id, filter)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(serde_json::to_value(views).unwrap()))
}

#[derive(Debug, serde::Deserialize)]
struct SubgraphQuery {
    entity_id: String,
    #[serde(default = "default_subgraph_depth")]
    depth: u32,
}

fn default_subgraph_depth() -> u32 {
    2
}

async fn case_subgraph(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<SubgraphQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let _case_id = parse_record_id(&id).map_err(|err| ApiError::bad_request(err.to_string()))?;
    let entity_id =
        parse_entity_id(&query.entity_id).map_err(|err| ApiError::bad_request(err.to_string()))?;
    let view = get_subgraph(&state.db, &entity_id, query.depth)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(serde_json::to_value(view).unwrap()))
}

async fn case_communities(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let case_id = parse_record_id(&id).map_err(|err| ApiError::bad_request(err.to_string()))?;
    let views = list_communities(&state.db, &case_id)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(serde_json::to_value(views).unwrap()))
}

async fn case_llm_calls(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(filter): Query<LlmCallFilter>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let case_id = parse_record_id(&id).map_err(|err| ApiError::bad_request(err.to_string()))?;
    let views = list_case_llm_calls(&state.db, &case_id, filter)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(serde_json::to_value(views).unwrap()))
}

async fn case_llm_traces(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(filter): Query<LlmTraceFilter>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let case_id = parse_record_id(&id).map_err(|err| ApiError::bad_request(err.to_string()))?;
    let views = list_case_llm_traces(&state.db, &case_id, filter)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(serde_json::to_value(views).unwrap()))
}

async fn llm_call_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let view = get_llm_call(&state.db, &id)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("llm call not found"))?;
    Ok(Json(serde_json::to_value(view).unwrap()))
}

async fn llm_trace_by_id(
    State(state): State<AppState>,
    Path(trace_id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let view = get_llm_trace(&state.db, &trace_id)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("llm trace not found"))?;
    Ok(Json(serde_json::to_value(view).unwrap()))
}

async fn ask(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(request): Json<meada_api::AskRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let case_id = parse_record_id(&id).map_err(|err| ApiError::bad_request(err.to_string()))?;
    let answer = ask_case(&state.db, &case_id, request)
        .await
        .map_err(|err| {
            let message = err.to_string();
            if message.contains("disabled") {
                ApiError::bad_request(message)
            } else {
                ApiError::internal(err)
            }
        })?;
    Ok(Json(serde_json::to_value(answer).unwrap()))
}

async fn chat_messages(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let case_id = parse_record_id(&id).map_err(|err| ApiError::bad_request(err.to_string()))?;
    let messages = list_chat_messages(&state.db, &case_id)
        .await
        .map_err(chat_api_error)?;
    Ok(Json(serde_json::to_value(messages).unwrap()))
}

async fn chat_send(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(request): Json<meada_api::ChatSendRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let case_id = parse_record_id(&id).map_err(|err| ApiError::bad_request(err.to_string()))?;
    let response = send_chat_message(&state.db, &case_id, request)
        .await
        .map_err(chat_api_error)?;
    Ok(Json(serde_json::to_value(response).unwrap()))
}

async fn chat_clear(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let case_id = parse_record_id(&id).map_err(|err| ApiError::bad_request(err.to_string()))?;
    let deleted = clear_chat_messages(&state.db, &case_id)
        .await
        .map_err(chat_api_error)?;
    Ok(Json(json!({ "deleted": deleted })))
}

fn chat_api_error(err: anyhow::Error) -> ApiError {
    let message = err.to_string();
    if message.contains("not found")
        || message.contains("disabled")
        || message.contains("requires")
        || message.contains("must not be empty")
    {
        if message.contains("not found") && !message.contains("case not found") {
            ApiError::not_found(message)
        } else if message.contains("case not found") {
            ApiError::not_found(message)
        } else {
            ApiError::bad_request(message)
        }
    } else {
        ApiError::internal(err)
    }
}

#[allow(dead_code)]
struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn not_found(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: message.into(),
        }
    }

    fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
        }
    }

    fn internal(err: anyhow::Error) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: err.to_string(),
        }
    }
}

impl axum::response::IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        let body = Json(ErrorResponse {
            error: self.message,
        });
        (self.status, body).into_response()
    }
}
