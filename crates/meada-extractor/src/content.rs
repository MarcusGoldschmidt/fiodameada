use std::path::Path;

use meada_storage::StorageService;
use tokio::fs::File;
use tokio::io::AsyncRead;

use crate::evidence::EvidenceInput;

pub enum ContentSource<'a> {
    Storage(&'a str),
    LocalPath(&'a str),
}

pub fn resolve_content_source(input: &EvidenceInput) -> Option<ContentSource<'_>> {
    if let Some(key) = input.storage_key.as_deref() {
        return Some(ContentSource::Storage(key));
    }
    if let Some(path) = input.local_path.as_deref() {
        return Some(ContentSource::LocalPath(path));
    }
    None
}

pub async fn read_bytes(
    source: ContentSource<'_>,
    storage: &dyn StorageService,
) -> anyhow::Result<Vec<u8>> {
    match source {
        ContentSource::Storage(key) => storage.get(key).await,
        ContentSource::LocalPath(path) => tokio::fs::read(path).await.map_err(Into::into),
    }
}

pub async fn open_reader(
    source: ContentSource<'_>,
    storage: &dyn StorageService,
) -> anyhow::Result<Box<dyn AsyncRead + Send + Unpin>> {
    match source {
        ContentSource::Storage(key) => storage.get_reader(key).await,
        ContentSource::LocalPath(path) => {
            let file = File::open(path).await?;
            Ok(Box::new(file))
        }
    }
}

pub fn local_path(input: &EvidenceInput) -> Option<&Path> {
    input.local_path.as_deref().map(Path::new)
}
