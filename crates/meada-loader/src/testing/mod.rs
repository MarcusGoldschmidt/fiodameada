use bytes::Bytes;
use chrono::Utc;
use meada_core::{SessionEventCollector, SessionEventLevel, SessionEventsConfig};
use tokio::io::AsyncReadExt;

use crate::error::RetryableReason;
use crate::item::{Item, ItemContent, ItemSpec};
use crate::pagination::Pagination;
use crate::result::LoadResult;
use crate::session::LoaderSession;

/// Implementação em memória de [`LoaderSession`] para testes de loaders.
///
/// Simula a lógica inline vs temp do runtime: itens pequenos ficam inline,
/// grandes vão para arquivos temporários simulados em memória.
pub struct MockSession {
    current: Pagination,
    inline_threshold: u64,
    pages: Vec<Pagination>,
    items: Vec<Item>,
    temp_files: Vec<(String, Bytes)>,
    events: SessionEventCollector,
}

impl MockSession {
    pub fn new(current: Pagination, inline_threshold: u64) -> Self {
        Self::with_events_config(current, inline_threshold, SessionEventsConfig::default())
    }

    pub fn with_events_config(
        current: Pagination,
        inline_threshold: u64,
        events_config: SessionEventsConfig,
    ) -> Self {
        Self {
            current,
            inline_threshold,
            pages: Vec::new(),
            items: Vec::new(),
            temp_files: Vec::new(),
            events: SessionEventCollector::new(events_config),
        }
    }

    pub fn temp_files(&self) -> &[(String, Bytes)] {
        &self.temp_files
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn pages(&self) -> &[Pagination] {
        &self.pages
    }

    pub fn events(&self) -> &[meada_core::SessionEvent] {
        self.events.events()
    }

    fn store_temp(&mut self, file_name: &str, data: Bytes) -> String {
        let path = format!("{}/{file_name}", self.temp_files.len());
        self.temp_files.push((path.clone(), data));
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
}

#[async_trait::async_trait]
impl LoaderSession for MockSession {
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
            let path = self.store_temp(&format!("{}.bin", spec.id), data);
            ItemContent::StoredTemp { path }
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
        let path = self.store_temp(file_name, Bytes::from(buf));
        Ok(self.push_item(spec, size, ItemContent::StoredTemp { path }))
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
        Ok(self.push_item(
            spec,
            metadata.len(),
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
