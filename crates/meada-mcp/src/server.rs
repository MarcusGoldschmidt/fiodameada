use std::sync::Arc;

use meada::DB;
use meada_api::{
    ask_case as api_ask_case, case_status, get_artifact, get_case as api_get_case,
    get_evidence_detail, get_job_detail, get_source as api_get_source,
    list_artifacts as api_list_artifacts, list_cases as api_list_cases,
    list_evidences as api_list_evidences, list_jobs as api_list_jobs,
    list_sources as api_list_sources, retrieve_chunks as api_retrieve_chunks,
    search_evidences, to_chunk_hit_views, AskRequest,
};
use meada_core::RetrieveRequest;
use meada_storage::StorageService;
use meada_worker::parse_record_id;
use rmcp::{
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::CallToolResult,
    tool, tool_handler, tool_router, ServerHandler,
};

use crate::params::{
    AskCaseParams, CaseIdParams, IdParams, ListArtifactsParams, ListEvidencesParams,
    ListJobsParams, ListSourcesParams, RetrieveChunksParams, SearchEvidencesParams,
};
use crate::util::{ok_json, tool_error, tool_option, tool_result};

#[derive(Clone)]
pub struct MeadaMcpServer {
    db: Arc<DB>,
    storage: Arc<dyn StorageService>,
    #[allow(dead_code)]
    tool_router: ToolRouter<Self>,
}

#[tool_router]
impl MeadaMcpServer {
    pub fn new(db: Arc<DB>, storage: Arc<dyn StorageService>) -> Self {
        Self {
            db,
            storage,
            tool_router: Self::tool_router(),
        }
    }

    #[tool(description = "List all investigation cases")]
    async fn list_cases(&self) -> CallToolResult {
        tool_result(api_list_cases(&self.db).await)
    }

    #[tool(description = "Get a case by id")]
    async fn get_case(&self, Parameters(params): Parameters<IdParams>) -> CallToolResult {
        tool_option(api_get_case(&self.db, &params.id).await)
    }

    #[tool(description = "Get pipeline status for a case (loaders, jobs, extractors)")]
    async fn get_case_status(
        &self,
        Parameters(params): Parameters<CaseIdParams>,
    ) -> CallToolResult {
        match parse_record_id(&params.case_id) {
            Ok(case_id) => tool_result(case_status(&self.db, &case_id).await),
            Err(err) => tool_error(err.to_string()),
        }
    }

    #[tool(description = "List data sources, optionally filtered by case")]
    async fn list_sources(
        &self,
        Parameters(params): Parameters<ListSourcesParams>,
    ) -> CallToolResult {
        tool_result(
            api_list_sources(&self.db, params.case_id.as_deref())
                .await
                .map(|sources| serde_json::json!({ "sources": sources })),
        )
    }

    #[tool(description = "Get a source by id")]
    async fn get_source(&self, Parameters(params): Parameters<IdParams>) -> CallToolResult {
        tool_option(api_get_source(&self.db, &params.id).await)
    }

    #[tool(description = "List evidences with optional filters")]
    async fn list_evidences(
        &self,
        Parameters(params): Parameters<ListEvidencesParams>,
    ) -> CallToolResult {
        tool_result(
            api_list_evidences(
                &self.db,
                params.case_id.as_deref(),
                params.source_id.as_deref(),
                params.parent_evidence_id.as_deref(),
                params.root_evidence_id.as_deref(),
                params.roots_only,
                params.limit,
                params.offset,
            )
            .await,
        )
    }

    #[tool(description = "Get evidence detail with artifacts, jobs, and children")]
    async fn get_evidence(&self, Parameters(params): Parameters<IdParams>) -> CallToolResult {
        tool_result(get_evidence_detail(&self.db, &params.id).await)
    }

    #[tool(description = "List artifacts by case or evidence")]
    async fn list_artifacts(
        &self,
        Parameters(params): Parameters<ListArtifactsParams>,
    ) -> CallToolResult {
        tool_result(
            api_list_artifacts(
                &self.db,
                params.case_id.as_deref(),
                params.evidence_id.as_deref(),
                params.root_evidence_id.as_deref(),
            )
            .await
            .map(|artifacts| serde_json::json!({ "artifacts": artifacts })),
        )
    }

    #[tool(description = "Get an artifact by id")]
    async fn get_artifact(&self, Parameters(params): Parameters<IdParams>) -> CallToolResult {
        tool_result(get_artifact(&self.db, &params.id).await)
    }

    #[tool(description = "List pipeline jobs for a case")]
    async fn list_jobs(&self, Parameters(params): Parameters<ListJobsParams>) -> CallToolResult {
        tool_result(
            api_list_jobs(
                &self.db,
                &params.case_id,
                params.topic.as_deref(),
                params.status.as_deref(),
            )
            .await
            .map(|jobs| serde_json::json!({ "jobs": jobs })),
        )
    }

    #[tool(description = "Get job detail with payload and events")]
    async fn get_job(&self, Parameters(params): Parameters<IdParams>) -> CallToolResult {
        tool_result(get_job_detail(&self.db, &params.id).await)
    }

    #[tool(description = "Full-text search over evidences and artifacts in a case")]
    async fn search_evidences(
        &self,
        Parameters(params): Parameters<SearchEvidencesParams>,
    ) -> CallToolResult {
        tool_result(
            search_evidences(
                &self.db,
                Some(self.storage.as_ref()),
                &params.case_id,
                &params.q,
                params.limit,
                params.offset,
            )
            .await,
        )
    }

    #[tool(description = "Retrieve indexed text chunks from a case (RAG search)")]
    async fn retrieve_chunks(
        &self,
        Parameters(params): Parameters<RetrieveChunksParams>,
    ) -> CallToolResult {
        match parse_record_id(&params.case_id) {
            Ok(case_id) => {
                let request = RetrieveRequest {
                    query: params.query,
                    mode: params.mode.into(),
                    top_k: params.top_k,
                    filters: params.filters.into(),
                };
                match api_retrieve_chunks(&self.db, &case_id, request).await {
                    Ok(response) => ok_json(serde_json::json!({
                        "hits": to_chunk_hit_views(response),
                    })),
                    Err(err) => tool_error(err.to_string()),
                }
            }
            Err(err) => tool_error(err.to_string()),
        }
    }

    #[tool(description = "Ask a question about a case using RAG (returns answer with citations)")]
    async fn ask_case(&self, Parameters(params): Parameters<AskCaseParams>) -> CallToolResult {
        match parse_record_id(&params.case_id) {
            Ok(case_id) => {
                let request = AskRequest {
                    query: params.query,
                    top_k: params.top_k,
                    mode: params.mode.into(),
                };
                match api_ask_case(&self.db, &case_id, request).await {
                    Ok(answer) => ok_json(answer),
                    Err(err) => tool_error(err.to_string()),
                }
            }
            Err(err) => tool_error(err.to_string()),
        }
    }
}

#[tool_handler(
    name = "fiodameada",
    version = "0.1.0",
    instructions = "Investigation server for Fio da Meada. Browse cases, evidences, artifacts, and pipeline jobs. Use ask_case or retrieve_chunks for RAG over indexed content (requires rag.enabled in case metadata)."
)]
impl ServerHandler for MeadaMcpServer {}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use meada_core::{
        ContentHash, CreateCaseInput, CreateEvidenceInput, CreateSourceInput, SourceConfig,
    };
    use meada_db::{DbConfig, connect};
    use meada_storage::FilesystemStorage;
    use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult};
    use serde_json::json;

    use super::*;
    use crate::params::{CaseIdParams, IdParams, ListJobsParams};

    async fn test_db() -> Arc<DB> {
        Arc::new(connect(&DbConfig::memory()).await.unwrap())
    }

    fn test_storage() -> Arc<dyn StorageService> {
        Arc::new(FilesystemStorage::new_temp().unwrap())
    }

    async fn seed(db: &DB) -> (String, String) {
        let case = meada_db::cases::create_case(
            db,
            CreateCaseInput {
                name: "mcp-test".to_string(),
                description: None,
                metadata: json!({}),
            },
        )
        .await
        .unwrap();

        let source = meada_db::sources::create_source(
            db,
            CreateSourceInput {
                case_id: case.id.clone(),
                name: "folder".to_string(),
                config: SourceConfig::folder("/tmp"),
                enabled: true,
                schedule: None,
            },
        )
        .await
        .unwrap();

        let evidence = meada_db::evidences::create_evidence(
            db,
            CreateEvidenceInput {
                case_id: case.id.clone(),
                parent_evidence_id: None,
                source_id: source.id.clone(),
                source_key: "file.txt".to_string(),
                hash: ContentHash::from_bytes(b"hello"),
                storage: None,
                local_path: Some("/tmp/file.txt".to_string()),
                mime_type: Some("text/plain".to_string()),
                size: 10,
                properties: json!({}),
                collected_at: chrono::Utc::now(),
                body_text: None,
            },
        )
        .await
        .unwrap();

        (
            meada_worker::record_id_to_string(&case.id),
            meada_worker::record_id_to_string(&evidence.id),
        )
    }

    fn result_text(result: CallToolResult) -> String {
        result
            .content
            .into_iter()
            .filter_map(|block| block.as_text().map(|text| text.text.clone()))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn assert_success(result: CallToolResult) {
        assert_ne!(result.is_error, Some(true), "{}", result_text(result.clone()));
    }

    #[tokio::test]
    async fn list_cases_tool_returns_seeded_case() {
        let db = test_db().await;
        let storage = test_storage();
        let (case_id, _) = seed(&db).await;
        let server = MeadaMcpServer::new(db, storage);

        let result = server.list_cases().await;
        assert_success(result.clone());
        assert!(result_text(result).contains(&case_id));
    }

    #[tokio::test]
    async fn get_case_tool_returns_case_json() {
        let db = test_db().await;
        let storage = test_storage();
        let (case_id, _) = seed(&db).await;
        let server = MeadaMcpServer::new(db, storage);

        let result = server
            .get_case(Parameters(IdParams { id: case_id.clone() }))
            .await;
        assert_success(result.clone());
        assert!(result_text(result).contains("mcp-test"));
    }

    #[tokio::test]
    async fn get_case_status_tool_returns_phase() {
        let db = test_db().await;
        let storage = test_storage();
        let (case_id, _) = seed(&db).await;
        let server = MeadaMcpServer::new(db, storage);

        let result = server
            .get_case_status(Parameters(CaseIdParams { case_id }))
            .await;
        assert_success(result.clone());
        assert!(result_text(result).contains("phase"));
    }

    #[tokio::test]
    async fn list_jobs_tool_requires_case_id() {
        let db = test_db().await;
        let storage = test_storage();
        let (case_id, _) = seed(&db).await;
        let server = MeadaMcpServer::new(db, storage);

        let result = server
            .list_jobs(Parameters(ListJobsParams {
                case_id,
                topic: None,
                status: None,
            }))
            .await;
        assert_success(result);
    }

    #[tokio::test]
    async fn server_exposes_fourteen_tools() {
        let db = test_db().await;
        let storage = test_storage();
        let server = MeadaMcpServer::new(db, storage);

        let count = server.tool_router.clone().into_iter().count();
        assert_eq!(count, 14);
    }
}
