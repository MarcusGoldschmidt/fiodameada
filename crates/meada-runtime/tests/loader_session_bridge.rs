use meada_runtime::{LoaderSessionBridge, RecordingLoaderSession, RuntimeBuilder, RuntimeError};
use meada_loader::{Pagination, PaginationKind};

#[tokio::test]
async fn loader_session_bridge_from_typescript() -> Result<(), RuntimeError> {
    let pagination = Pagination::new(
        "FETCH",
        PaginationKind::Cursor {
            cursor: "https://example.com".to_string(),
        },
    );
    let recording = RecordingLoaderSession::new(pagination.clone());
    let tracking = recording.tracking();
    let bridge = LoaderSessionBridge::attach(Box::new(recording));

    let mut runtime = RuntimeBuilder::new()
        .op_state(move |state| {
            let _ = state.take::<LoaderSessionBridge>();
            state.put(bridge);
        })
        .build()?;

    runtime
        .execute_script_async(
            "<test>",
            r#"
const current = await meada.loader.currentPagination();
if (current.key !== "FETCH") throw new Error(`key=${current.key}`);
await meada.loader.addChildPage("CRAWL", { type: "Cursor", cursor: "https://example.com/list" });
await meada.loader.addItem(
  {
    id: "page-1",
    item_group: "PAGES",
    source_key: "https://example.com",
    content_type: "text/html",
    properties: { title: "Example" },
  },
  "<html></html>",
);
console.log("loader ok");
"#,
        )
        .await?;

    let snapshot = tracking.snapshot().await;
    assert_eq!(snapshot.pages.len(), 1);
    assert_eq!(snapshot.pages[0].key, "CRAWL");
    assert_eq!(snapshot.items.len(), 1);
    assert_eq!(snapshot.items[0].0.id, "page-1");
    assert_eq!(snapshot.items[0].0.source_key, "https://example.com");
    assert_eq!(
        snapshot.items[0].0.content_type.as_deref(),
        Some("text/html")
    );
    assert_eq!(
        String::from_utf8_lossy(&snapshot.items[0].1),
        "<html></html>"
    );

    Ok(())
}
