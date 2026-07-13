use std::fs::{FileType, Metadata};
use std::io;
use std::path::{Path, PathBuf};

use bytes::Bytes;
use meada_loader::{
    FatalReason, ItemGroup, ItemSpec, Loader, LoaderError, LoaderSession, Pagination,
    PaginationKind, RetryableReason,
};

mod properties;

const PAGINATION_DIR: &str = "DIR";
const PAGINATION_FILE: &str = "FILE";

pub struct FolderLoader {
    pub path: String,
    pub copy_blobs: bool,
}

impl FolderLoader {
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            copy_blobs: false,
        }
    }

    pub fn with_copy_blobs(path: impl Into<String>, copy_blobs: bool) -> Self {
        Self {
            path: path.into(),
            copy_blobs,
        }
    }
}

#[async_trait::async_trait]
impl Loader for FolderLoader {
    fn kind(&self) -> &'static str {
        "folder"
    }

    async fn load(
        &self,
        session: &mut dyn LoaderSession,
        pagination: Pagination,
    ) -> Result<(), LoaderError> {
        if self.path.is_empty() {
            return Ok(());
        }

        if is_dir_pass(&pagination) {
            list_directory(self, session, &pagination).await?;
            return Ok(());
        }

        if pagination.key == PAGINATION_FILE {
            read_file(self, session, &pagination).await?;
        }

        Ok(())
    }
}

fn is_dir_pass(pagination: &Pagination) -> bool {
    if pagination.key == PAGINATION_DIR {
        return true;
    }

    if pagination.parent_id.is_some() {
        return false;
    }

    matches!(&pagination.kind, PaginationKind::None)
        || matches!(
            &pagination.kind,
            PaginationKind::Cursor { cursor } if cursor.is_empty()
        )
}

fn resolve_search_path<'a>(loader: &'a FolderLoader, pagination: &'a Pagination) -> &'a str {
    match &pagination.kind {
        PaginationKind::None => loader.path.as_str(),
        PaginationKind::Cursor { cursor } if cursor.is_empty() => loader.path.as_str(),
        PaginationKind::Cursor { cursor } => cursor.as_str(),
        _ => loader.path.as_str(),
    }
}

fn cursor_path(pagination: &Pagination) -> Result<&str, LoaderError> {
    let PaginationKind::Cursor { cursor } = &pagination.kind else {
        return Err(LoaderError::Fatal(FatalReason::UnsupportedPagination {
            kind: format!("expected cursor, got {:?}", pagination.kind),
        }));
    };
    Ok(cursor.as_str())
}

fn join_path(base: &str, name: &str) -> String {
    Path::new(base).join(name).to_string_lossy().into_owned()
}

fn folder_spec(path: &str, metadata: &Metadata, file_type: &FileType) -> ItemSpec {
    ItemSpec {
        id: path.to_string(),
        source_key: path.to_string(),
        item_group: ItemGroup::new("FOLDERS"),
        content_type: None,
        properties: properties::build_properties(Path::new(path), metadata, file_type),
    }
}

fn file_spec(path: &str, metadata: &Metadata, file_type: &FileType) -> ItemSpec {
    ItemSpec {
        id: path.to_string(),
        source_key: path.to_string(),
        item_group: ItemGroup::new("FILES"),
        content_type: None,
        properties: properties::build_properties(Path::new(path), metadata, file_type),
    }
}

fn map_io_error(err: io::Error) -> LoaderError {
    match err.kind() {
        io::ErrorKind::NotFound => LoaderError::Fatal(FatalReason::NotFound {
            resource: err.to_string(),
        }),
        io::ErrorKind::PermissionDenied => LoaderError::Fatal(FatalReason::Forbidden {
            message: err.to_string(),
        }),
        _ => LoaderError::Retryable(RetryableReason::TempIo {
            message: err.to_string(),
        }),
    }
}

async fn list_directory(
    loader: &FolderLoader,
    session: &mut dyn LoaderSession,
    pagination: &Pagination,
) -> Result<(), LoaderError> {
    let search_path = resolve_search_path(loader, pagination);

    let metadata = tokio::fs::metadata(search_path)
        .await
        .map_err(map_io_error)?;

    if !metadata.is_dir() {
        return Ok(());
    }

    let mut entries = tokio::fs::read_dir(search_path)
        .await
        .map_err(map_io_error)?;

    while let Some(entry) = entries.next_entry().await.map_err(map_io_error)? {
        let entry_metadata = entry.metadata().await.map_err(map_io_error)?;
        let file_type = entry_metadata.file_type();
        let full_path = join_path(search_path, entry.file_name().to_string_lossy().as_ref());

        if file_type.is_dir() {
            session
                .add_item(
                    folder_spec(&full_path, &entry_metadata, &file_type),
                    Bytes::new(),
                )
                .await
                .map_err(LoaderError::Retryable)?;
            session.add_child_page(PAGINATION_DIR, PaginationKind::Cursor { cursor: full_path });
        } else {
            session.add_child_page(
                PAGINATION_FILE,
                PaginationKind::Cursor { cursor: full_path },
            );
        }
    }

    Ok(())
}

async fn read_file(
    loader: &FolderLoader,
    session: &mut dyn LoaderSession,
    pagination: &Pagination,
) -> Result<(), LoaderError> {
    let file_path = cursor_path(pagination)?;
    let metadata = tokio::fs::metadata(file_path).await.map_err(map_io_error)?;

    if metadata.is_dir() {
        return Err(LoaderError::Fatal(FatalReason::InvalidPagination {
            message: format!("{file_path} is not a file"),
        }));
    }

    let file_type = metadata.file_type();
    let spec = file_spec(file_path, &metadata, &file_type);

    if loader.copy_blobs {
        let path = PathBuf::from(file_path);
        let file_name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| file_path.to_string());

        let mut file = tokio::fs::File::open(&path).await.map_err(map_io_error)?;

        session
            .add_item_from_reader(spec, &file_name, &mut file)
            .await
            .map_err(LoaderError::Retryable)?;
    } else {
        session
            .add_item_by_reference(spec, file_path)
            .await
            .map_err(LoaderError::Retryable)?;
    }

    Ok(())
}
