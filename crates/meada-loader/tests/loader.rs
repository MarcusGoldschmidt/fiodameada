use std::time::Duration;

use bytes::Bytes;
use chrono::Utc;
use meada_loader::{
    FatalReason, Item, ItemContent, ItemGroup, ItemSpec, Loader, LoaderError, LoaderSession,
    Pagination, PaginationKind, RetryableReason, SkipReason,
};
use meada_loader::testing::MockSession;

fn spec(id: &str, group: &str) -> ItemSpec {
    ItemSpec {
        id: id.to_string(),
        item_group: ItemGroup::new(group),
        source_key: format!("https://example.com/{id}"),
        content_type: Some("application/pdf".to_string()),
        properties: serde_json::json!({}),
    }
}

// ---------------------------------------------------------------------------
// Mock Loader — carrega 2 itens de grupos distintos e descobre a próxima page.
// ---------------------------------------------------------------------------

struct MockLoader;

#[async_trait::async_trait]
impl Loader for MockLoader {
    fn kind(&self) -> &'static str {
        "mock"
    }

    async fn load(
        &self,
        session: &mut dyn LoaderSession,
        pagination: Pagination,
    ) -> Result<(), LoaderError> {
        let PaginationKind::Page { page, .. } = pagination.kind else {
            return Err(LoaderError::Fatal(FatalReason::UnsupportedPagination {
                kind: "expected page".to_string(),
            }));
        };

        session
            .add_item(spec("ata-1", "ATAS"), Bytes::from_static(b"ata pequena"))
            .await
            .map_err(LoaderError::Retryable)?;
        session
            .add_item(spec("carta-1", "CARTAS"), Bytes::from(vec![0u8; 4096]))
            .await
            .map_err(LoaderError::Retryable)?;

        session.add_child_page(
            "mock:next",
            PaginationKind::Page {
                page: page + 1,
                per_page: 10,
            },
        );

        Ok(())
    }
}

#[tokio::test]
async fn mock_loader_produces_items_and_next_page() {
    let pagination = Pagination::new("mock:1", PaginationKind::Page { page: 1, per_page: 10 });
    let mut session = MockSession::new(pagination.clone(), 1024);

    let loader = MockLoader;
    loader.load(&mut session, pagination).await.unwrap();

    let result = session.into_result();

    assert_eq!(result.items.len(), 2);
    assert_eq!(result.pages.len(), 1);

    // Item pequeno fica inline; grande vai para temp.
    let ata = &result.items[0];
    assert_eq!(ata.item_group, ItemGroup::new("ATAS"));
    assert!(matches!(ata.content, ItemContent::Inline { .. }));
    assert_eq!(ata.size, 11);

    let carta = &result.items[1];
    assert_eq!(carta.item_group, ItemGroup::new("CARTAS"));
    assert!(matches!(carta.content, ItemContent::StoredTemp { .. }));
    assert_eq!(carta.size, 4096);

    // Próxima page é filha da paginação atual.
    let next = &result.pages[0];
    assert_eq!(next.parent_id.as_deref(), Some("mock:1"));
    assert_eq!(next.kind, PaginationKind::Page { page: 2, per_page: 10 });
}

#[tokio::test]
async fn add_item_from_reader_always_stores_temp() {
    let pagination = Pagination::new("mock:1", PaginationKind::Cursor {
        cursor: "abc".to_string(),
    });
    let mut session = MockSession::new(pagination, u64::MAX);

    let mut reader = &b"streamed content"[..];
    let item = session
        .add_item_from_reader(spec("doc-1", "DOCS"), "doc-1.pdf", &mut reader)
        .await
        .unwrap();

    // Mesmo com threshold infinito, stream sempre vai para temp.
    assert!(matches!(item.content, ItemContent::StoredTemp { .. }));
    assert_eq!(item.size, 16);
    assert_eq!(session.temp_files().len(), 1);
}

#[tokio::test]
async fn unsupported_pagination_is_fatal() {
    let pagination = Pagination::new("mock:1", PaginationKind::IntCursor { cursor: 7 });
    let mut session = MockSession::new(pagination.clone(), 1024);

    let err = MockLoader.load(&mut session, pagination).await.unwrap_err();
    assert!(err.is_fatal());
}

// ---------------------------------------------------------------------------
// Serde roundtrips
// ---------------------------------------------------------------------------

#[test]
fn pagination_kind_serde_roundtrip() {
    let kinds = vec![
        PaginationKind::Page { page: 3, per_page: 50 },
        PaginationKind::Cursor { cursor: "abc".to_string() },
        PaginationKind::Struct { value: serde_json::json!({"offset": 10}) },
        PaginationKind::IntCursor { cursor: 42 },
        PaginationKind::FloatCursor { cursor: 1.5 },
        PaginationKind::CursorJson { json: r#"{"a":1}"#.to_string() },
    ];

    for kind in kinds {
        let pagination = Pagination {
            key: "k".to_string(),
            parent_id: Some("parent".to_string()),
            kind: kind.clone(),
        };
        let json = serde_json::to_string(&pagination).unwrap();
        let back: Pagination = serde_json::from_str(&json).unwrap();
        assert_eq!(back.kind, kind);
        assert_eq!(back.parent_id.as_deref(), Some("parent"));
    }
}

#[test]
fn pagination_kind_uses_type_tag() {
    let kind = PaginationKind::Cursor { cursor: "abc".to_string() };
    let json = serde_json::to_value(&kind).unwrap();
    assert_eq!(json["type"], "Cursor");
    assert_eq!(json["cursor"], "abc");
}

#[test]
fn item_serde_roundtrip() {
    for content in [
        ItemContent::Inline { data: Bytes::from_static(b"abc") },
        ItemContent::StoredTemp { path: "0/file.pdf".to_string() },
    ] {
        let item = Item {
            id: "i-1".to_string(),
            item_group: ItemGroup::new("ATAS"),
            source_key: "https://example.com/i-1".to_string(),
            content_type: None,
            size: 3,
            content: content.clone(),
            properties: serde_json::json!({"etag": "xyz"}),
            collected_at: Utc::now(),
        };
        let json = serde_json::to_string(&item).unwrap();
        let back: Item = serde_json::from_str(&json).unwrap();
        assert_eq!(back, item);
    }
}

// ---------------------------------------------------------------------------
// LoaderError helpers
// ---------------------------------------------------------------------------

#[test]
fn error_group_helpers() {
    let skipped = LoaderError::Skipped(SkipReason::EmptyPage);
    assert!(skipped.is_skipped());
    assert!(!skipped.is_retryable());
    assert!(!skipped.is_fatal());

    let retryable = LoaderError::Retryable(RetryableReason::Timeout {
        operation: "connect".to_string(),
    });
    assert!(retryable.is_retryable());

    let fatal = LoaderError::Fatal(FatalReason::NotFound {
        resource: "page".to_string(),
    });
    assert!(fatal.is_fatal());
}

#[test]
fn retry_after_only_for_rate_limited() {
    let rate_limited = LoaderError::Retryable(RetryableReason::RateLimited {
        retry_after: Some(Duration::from_secs(30)),
    });
    assert_eq!(rate_limited.retry_after(), Some(Duration::from_secs(30)));

    let timeout = LoaderError::Retryable(RetryableReason::Timeout {
        operation: "read".to_string(),
    });
    assert_eq!(timeout.retry_after(), None);
}

#[test]
fn display_reason_is_readable() {
    let err = LoaderError::Skipped(SkipReason::AlreadyProcessed {
        key: "doc-9".to_string(),
    });
    assert_eq!(err.display_reason(), "skipped: already processed: doc-9");
}

#[test]
fn mock_session_records_events_with_properties() {
    use meada_core::{SessionEventLevel, SessionEventMode, SessionEventsConfig};
    use meada_loader::LoaderSession;

    let pagination = Pagination::new("mock:1", PaginationKind::None);
    let mut session = MockSession::with_events_config(
        pagination,
        1024,
        SessionEventsConfig {
            mode: SessionEventMode::Store,
            min_level: SessionEventLevel::Info,
        },
    );

    session.event(
        SessionEventLevel::Debug,
        "ignored",
        serde_json::json!({}),
    );
    session.event(
        SessionEventLevel::Info,
        "found files",
        serde_json::json!({"count": 2}),
    );

    let result = session.into_result();
    assert_eq!(result.events.len(), 1);
    assert_eq!(result.events[0].message, "found files");
    assert_eq!(result.events[0].properties["count"], 2);
}
