use std::fs;
use std::path::Path;

use folder_loader::FolderLoader;
use meada_loader::{
    FatalReason, ItemContent, ItemGroup, Loader, LoaderError, LoaderSession, Pagination,
    PaginationKind,
};
use meada_loader::testing::MockSession;
use tempfile::TempDir;

fn root_pagination() -> Pagination {
    Pagination::new(
        "folder:root",
        PaginationKind::Cursor {
            cursor: String::new(),
        },
    )
}

fn setup_tree() -> (TempDir, String) {
    let temp = TempDir::new().unwrap();
    let root = temp.path().to_string_lossy().into_owned();
    fs::create_dir(root_path(&root, "subdir")).unwrap();
    fs::write(root_path(&root, "doc.txt"), b"hello file").unwrap();
    (temp, root)
}

fn root_path(root: &str, name: &str) -> String {
    Path::new(root).join(name).to_string_lossy().into_owned()
}

async fn run_loader(loader: &FolderLoader, pagination: Pagination) -> MockSession {
    let mut session = MockSession::new(pagination.clone(), u64::MAX);
    loader.load(&mut session, pagination).await.unwrap();
    session
}

#[tokio::test]
async fn empty_base_path_is_noop() {
    let loader = FolderLoader::new("");
    let session = run_loader(&loader, root_pagination()).await;
    let result = session.into_result();

    assert_eq!(result.items.len(), 0);
    assert_eq!(result.pages.len(), 0);
}

#[tokio::test]
async fn root_lists_entries() {
    let (_temp, root) = setup_tree();
    let loader = FolderLoader::new(&root);
    let session = run_loader(&loader, root_pagination()).await;
    let result = session.into_result();

    assert_eq!(result.items.len(), 1);
    assert_eq!(result.pages.len(), 2);

    let folder = &result.items[0];
    assert_eq!(folder.item_group, ItemGroup::new("FOLDERS"));
    assert_eq!(folder.source_key, root_path(&root, "subdir"));
    assert!(matches!(folder.content, ItemContent::Inline { .. }));
    assert_eq!(folder.size, 0);
    assert_eq!(folder.properties["kind"], "directory");
    assert_eq!(folder.properties["name"], "subdir");
    assert!(folder.properties["os_size"].is_number());
    assert_eq!(folder.properties["is_symlink"], false);
    assert_eq!(folder.properties["is_hidden"], false);

    let dir_page = result
        .pages
        .iter()
        .find(|page| page.key == "DIR")
        .expect("DIR page");
    assert_eq!(
        dir_page.kind,
        PaginationKind::Cursor {
            cursor: root_path(&root, "subdir"),
        }
    );

    let file_page = result
        .pages
        .iter()
        .find(|page| page.key == "FILE")
        .expect("FILE page");
    assert_eq!(
        file_page.kind,
        PaginationKind::Cursor {
            cursor: root_path(&root, "doc.txt"),
        }
    );
}

#[tokio::test]
async fn dir_job_lists_nested() {
    let (_temp, root) = setup_tree();
    fs::write(root_path(&root, "subdir/nested.txt"), b"nested").unwrap();

    let loader = FolderLoader::new(&root);
    let pagination = Pagination::new(
        "DIR",
        PaginationKind::Cursor {
            cursor: root_path(&root, "subdir"),
        },
    );
    let session = run_loader(&loader, pagination).await;
    let result = session.into_result();

    assert_eq!(result.items.len(), 0);
    assert_eq!(result.pages.len(), 1);
    assert_eq!(
        result.pages[0].kind,
        PaginationKind::Cursor {
            cursor: root_path(&root, "subdir/nested.txt"),
        }
    );
}

#[tokio::test]
async fn file_job_reads_content() {
    let (_temp, root) = setup_tree();
    let loader = FolderLoader::new(&root);
    let pagination = Pagination::new(
        "FILE",
        PaginationKind::Cursor {
            cursor: root_path(&root, "doc.txt"),
        },
    );

    let mut session = MockSession::new(pagination.clone(), u64::MAX);
    loader
        .load(&mut session, pagination)
        .await
        .expect("file load should succeed");
    let result = session.into_result();

    assert_eq!(result.items.len(), 1);
    assert_eq!(result.pages.len(), 0);

    let file = &result.items[0];
    assert_eq!(file.item_group, ItemGroup::new("FILES"));
    assert_eq!(file.source_key, root_path(&root, "doc.txt"));
    assert!(matches!(file.content, ItemContent::Referenced { .. }));
    assert_eq!(file.size, 10);
    assert_eq!(file.properties["kind"], "file");
    assert_eq!(file.properties["name"], "doc.txt");
    assert_eq!(file.properties["extension"], "txt");
    assert_eq!(file.properties["os_size"], 10);
    assert_eq!(file.properties["is_symlink"], false);
    assert_eq!(file.properties["is_hidden"], false);
    assert!(file.properties["modified_at"].is_string());
}

#[tokio::test]
async fn file_job_copies_content_when_copy_blobs_enabled() {
    let (_temp, root) = setup_tree();
    let loader = FolderLoader::with_copy_blobs(&root, true);
    let pagination = Pagination::new(
        "FILE",
        PaginationKind::Cursor {
            cursor: root_path(&root, "doc.txt"),
        },
    );

    let mut session = MockSession::new(pagination.clone(), u64::MAX);
    loader
        .load(&mut session, pagination)
        .await
        .expect("file load should succeed");
    let result = session.into_result();

    let file = &result.items[0];
    assert!(matches!(file.content, ItemContent::StoredTemp { .. }));
    assert_eq!(file.size, 10);
}

#[tokio::test]
async fn file_job_rejects_directory() {
    let (_temp, root) = setup_tree();
    let loader = FolderLoader::new(&root);
    let pagination = Pagination::new(
        "FILE",
        PaginationKind::Cursor {
            cursor: root_path(&root, "subdir"),
        },
    );

    let mut session = MockSession::new(pagination.clone(), u64::MAX);
    let err = loader
        .load(&mut session, pagination)
        .await
        .expect_err("directory should not be read as file");

    assert!(matches!(
        err,
        LoaderError::Fatal(FatalReason::InvalidPagination { .. })
    ));
}

#[tokio::test]
async fn missing_path_is_error() {
    let loader = FolderLoader::new("/definitely/missing/path");
    let mut session = MockSession::new(root_pagination(), u64::MAX);
    let err = loader
        .load(&mut session, root_pagination())
        .await
        .expect_err("missing path should fail");

    assert!(err.is_fatal() || err.is_retryable());
}

#[tokio::test]
async fn root_pagination_none_lists_entries() {
    let (_temp, root) = setup_tree();
    let loader = FolderLoader::new(&root);
    let pagination = Pagination::new("$$MEADA_ROOT_PAGINATION", PaginationKind::None);
    let session = run_loader(&loader, pagination).await;
    let result = session.into_result();

    assert_eq!(result.items.len(), 1);
    assert_eq!(result.pages.len(), 2);
    assert_eq!(result.items[0].properties["kind"], "directory");
}

#[cfg(unix)]
#[tokio::test]
async fn properties_include_unix_fields() {
    let (_temp, root) = setup_tree();
    let loader = FolderLoader::new(&root);
    let pagination = Pagination::new(
        "FILE",
        PaginationKind::Cursor {
            cursor: root_path(&root, "doc.txt"),
        },
    );

    let mut session = MockSession::new(pagination.clone(), u64::MAX);
    loader.load(&mut session, pagination).await.unwrap();
    let result = session.into_result();

    let props = &result.items[0].properties;
    assert!(props["mode"].is_number());
    assert!(props["dev"].is_number());
    assert!(props["ino"].is_number());
    assert!(props["nlink"].is_number());
    assert!(props["uid"].is_number());
    assert!(props["gid"].is_number());
}
