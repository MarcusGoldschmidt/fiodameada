use std::path::PathBuf;

use bytes::Bytes;
use chrono::Utc;
use meada_core::{SessionEventCollector, SessionEventLevel, SessionEventsConfig};
use tempfile::TempDir;
use tokio::io::AsyncReadExt;

use crate::item::{Item, ItemContent, ItemSpec};
use crate::pagination::Pagination;
use crate::result::LoadResult;
use crate::session::LoaderSession;
use crate::RetryableReason;

pub struct SessionFinish {
    pub result: LoadResult,
    _temp_dir: TempDir,
}

pub struct FsLoaderSession {
    _temp_dir: TempDir,
    temp_root: PathBuf,
    current: Pagination,
    inline_threshold: u64,
    pages: Vec<Pagination>,
    items: Vec<Item>,
    temp_counter: u64,
    events: SessionEventCollector,
}

impl FsLoaderSession {
    pub fn new(
        current: Pagination,
        inline_threshold: u64,
        events_config: SessionEventsConfig,
    ) -> anyhow::Result<Self> {
        let temp_dir = TempDir::new()?;
        let temp_root = temp_dir.path().to_path_buf();

        Ok(Self {
            _temp_dir: temp_dir,
            temp_root,
            current,
            inline_threshold,
            pages: Vec::new(),
            items: Vec::new(),
            temp_counter: 0,
            events: SessionEventCollector::new(events_config),
        })
    }

    fn next_temp_path(&mut self, file_name: &str) -> PathBuf {
        let path = self.temp_root.join(format!("{}_{file_name}", self.temp_counter));
        self.temp_counter += 1;
        path
    }

    fn push_item(&mut self, spec: ItemSpec, size: u64, content: ItemContent) -> Item {
        let item = Item {
            id: spec.id,
            item_group: spec.item_group,
            source_key: spec.source_key,
            content_type: spec.content_type,
            size,
            content,
            properties: spec.properties,
            collected_at: Utc::now(),
        };
        self.items.push(item.clone());
        item
    }

    pub fn finish(self) -> SessionFinish {
        SessionFinish {
            result: LoadResult {
                pages: self.pages,
                items: self.items,
                events: self.events.take_events(),
            },
            _temp_dir: self._temp_dir,
        }
    }
}

#[async_trait::async_trait]
impl LoaderSession for FsLoaderSession {
    fn current_pagination(&self) -> &Pagination {
        &self.current
    }

    fn add_page(&mut self, pagination: Pagination) {
        self.pages.push(pagination);
    }

    async fn add_item(
        &mut self,
        spec: ItemSpec,
        data: Bytes,
    ) -> Result<Item, RetryableReason> {
        let size = data.len() as u64;
        let content = if size <= self.inline_threshold {
            ItemContent::Inline { data }
        } else {
            let path = self.next_temp_path(&format!("{}.bin", spec.id));
            tokio::fs::write(&path, &data)
                .await
                .map_err(|e| RetryableReason::TempIo {
                    message: e.to_string(),
                })?;
            ItemContent::StoredTemp {
                path: path.to_string_lossy().into_owned(),
            }
        };
        Ok(self.push_item(spec, size, content))
    }

    async fn add_item_from_reader(
        &mut self,
        spec: ItemSpec,
        file_name: &str,
        reader: &mut (dyn tokio::io::AsyncRead + Send + Unpin),
    ) -> Result<Item, RetryableReason> {
        let mut buf = Vec::new();
        reader
            .read_to_end(&mut buf)
            .await
            .map_err(|e| RetryableReason::TempIo {
                message: e.to_string(),
            })?;
        let size = buf.len() as u64;
        let path = self.next_temp_path(file_name);
        tokio::fs::write(&path, &buf)
            .await
            .map_err(|e| RetryableReason::TempIo {
                message: e.to_string(),
            })?;
        Ok(self.push_item(
            spec,
            size,
            ItemContent::StoredTemp {
                path: path.to_string_lossy().into_owned(),
            },
        ))
    }

    async fn add_item_by_reference(
        &mut self,
        spec: ItemSpec,
        path: &str,
    ) -> Result<Item, RetryableReason> {
        let metadata = tokio::fs::metadata(path)
            .await
            .map_err(|e| RetryableReason::TempIo {
                message: e.to_string(),
            })?;
        let size = metadata.len();
        Ok(self.push_item(
            spec,
            size,
            ItemContent::Referenced {
                path: path.to_string(),
            },
        ))
    }

    fn into_result(self) -> LoadResult {
        LoadResult {
            pages: self.pages,
            items: self.items,
            events: self.events.take_events(),
        }
    }

    fn event(
        &mut self,
        level: SessionEventLevel,
        message: &str,
        properties: serde_json::Value,
    ) {
        self.events.record(level, message, properties);
    }
}
