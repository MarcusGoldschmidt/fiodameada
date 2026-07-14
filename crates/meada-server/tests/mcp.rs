use std::sync::Arc;

use meada_db::{DbConfig, connect};
use meada_server::app;
use meada_storage::FilesystemStorage;
use tokio::net::TcpListener;

const INIT_BODY: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#;

async fn test_db() -> Arc<meada::DB> {
    Arc::new(connect(&DbConfig::memory()).await.unwrap())
}

fn test_storage() -> Arc<dyn meada_storage::StorageService> {
    Arc::new(FilesystemStorage::new_temp().unwrap())
}

#[tokio::test]
async fn mcp_endpoint_accepts_initialize() {
    let db = test_db().await;
    let storage = test_storage();
    let router = app(db, storage, true);

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });

    let client = reqwest::Client::new();
    let url = format!("http://{addr}/mcp");
    let response = client
        .post(&url)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .body(INIT_BODY)
        .send()
        .await
        .expect("request");

    assert_eq!(response.status(), 200);

    let body = response.text().await.expect("body");
    assert!(
        body.contains("fiodameada") || body.contains("result"),
        "unexpected MCP initialize response: {body}"
    );
}

#[tokio::test]
async fn mcp_endpoint_lists_fourteen_tools_after_handshake() {
    let db = test_db().await;
    let storage = test_storage();
    let router = app(db, storage, true);

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });

    let client = reqwest::Client::new();
    let url = format!("http://{addr}/mcp");

    let init = client
        .post(&url)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .body(INIT_BODY)
        .send()
        .await
        .expect("initialize");

    let session_id = init
        .headers()
        .get("mcp-session-id")
        .and_then(|value| value.to_str().ok())
        .expect("session id")
        .to_string();

    client
        .post(&url)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .header("mcp-session-id", &session_id)
        .body(r#"{"jsonrpc":"2.0","method":"notifications/initialized","params":{}}"#)
        .send()
        .await
        .expect("initialized notification");

    let tools = client
        .post(&url)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .header("mcp-session-id", &session_id)
        .body(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#)
        .send()
        .await
        .expect("tools/list");

    let body = tools.text().await.expect("tools body");
    for name in [
        "list_cases",
        "get_case",
        "get_case_status",
        "list_sources",
        "get_source",
        "list_evidences",
        "get_evidence",
        "list_artifacts",
        "get_artifact",
        "list_jobs",
        "get_job",
        "search_evidences",
        "retrieve_chunks",
        "ask_case",
    ] {
        assert!(body.contains(name), "missing tool {name} in {body}");
    }
}
