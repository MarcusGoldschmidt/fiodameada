use std::sync::Arc;

use bytes::Bytes;
use meada_core::{SessionEventCollector, SessionEventLevel, SessionEventsConfig};
use meada_loader::{
    FsLoaderSession, Item, ItemContent, ItemSpec, LoaderSession, Pagination, PaginationKind,
};
use tokio::sync::Mutex;

use crate::error::RuntimeError;

pub type DynLoaderSession = Box<dyn LoaderSession + Send>;

enum StoredSession {
    Fs(FsLoaderSession),
    Dyn(DynLoaderSession),
}

impl StoredSession {
    fn as_trait(&mut self) -> &mut dyn LoaderSession {
        match self {
            Self::Fs(session) => session,
            Self::Dyn(session) => session.as_mut(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SessionSnapshot {
    pub pages: Vec<Pagination>,
    pub items: Vec<(ItemSpec, Bytes)>,
}

/// In-memory loader session for tests and staging.
pub struct RecordingLoaderSession {
    current: Pagination,
    pages: Arc<Mutex<Vec<Pagination>>>,
    items: Arc<Mutex<Vec<(ItemSpec, Bytes)>>>,
    events: SessionEventCollector,
}

impl RecordingLoaderSession {
    pub fn new(current: Pagination) -> Self {
        Self::with_config(current, SessionEventsConfig::default())
    }

    pub fn with_config(current: Pagination, events_config: SessionEventsConfig) -> Self {
        Self {
            current,
            pages: Arc::new(Mutex::new(Vec::new())),
            items: Arc::new(Mutex::new(Vec::new())),
            events: SessionEventCollector::new(events_config),
        }
    }

    pub async fn snapshot(&self) -> SessionSnapshot {
        SessionSnapshot {
            pages: self.pages.lock().await.clone(),
            items: self.items.lock().await.clone(),
        }
    }

    pub fn tracking(&self) -> SessionTracking {
        SessionTracking {
            pages: Arc::clone(&self.pages),
            items: Arc::clone(&self.items),
        }
    }
}

#[derive(Clone)]
pub struct SessionTracking {
    pages: Arc<Mutex<Vec<Pagination>>>,
    items: Arc<Mutex<Vec<(ItemSpec, Bytes)>>>,
}

impl SessionTracking {
    pub async fn snapshot(&self) -> SessionSnapshot {
        SessionSnapshot {
            pages: self.pages.lock().await.clone(),
            items: self.items.lock().await.clone(),
        }
    }
}

#[async_trait::async_trait]
impl LoaderSession for RecordingLoaderSession {
    fn current_pagination(&self) -> &Pagination {
        &self.current
    }

    fn add_page(&mut self, pagination: Pagination) {
        if let Ok(mut pages) = self.pages.try_lock() {
            pages.push(pagination);
        }
    }

    async fn add_item(
        &mut self,
        spec: ItemSpec,
        data: Bytes,
    ) -> Result<Item, meada_loader::RetryableReason> {
        let size = data.len() as u64;
        self.items.lock().await.push((spec.clone(), data.clone()));
        Ok(Item {
            id: spec.id,
            item_group: spec.item_group,
            source_key: spec.source_key,
            content_type: spec.content_type,
            size,
            content: ItemContent::Inline { data },
            properties: spec.properties,
            collected_at: chrono::Utc::now(),
        })
    }

    async fn add_item_from_reader(
        &mut self,
        _spec: ItemSpec,
        _file_name: &str,
        _reader: &mut (dyn tokio::io::AsyncRead + Send + Unpin),
    ) -> Result<Item, meada_loader::RetryableReason> {
        unimplemented!("RecordingLoaderSession::add_item_from_reader is not supported")
    }

    async fn add_item_by_reference(
        &mut self,
        spec: ItemSpec,
        path: &str,
    ) -> Result<Item, meada_loader::RetryableReason> {
        let size = tokio::fs::metadata(path)
            .await
            .map(|m| m.len())
            .unwrap_or(0);
        Ok(Item {
            id: spec.id,
            item_group: spec.item_group,
            source_key: spec.source_key,
            content_type: spec.content_type,
            size,
            content: ItemContent::Referenced {
                path: path.to_string(),
            },
            properties: spec.properties,
            collected_at: chrono::Utc::now(),
        })
    }

    fn into_result(self) -> meada_loader::LoadResult {
        unimplemented!("use snapshot() instead")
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

/// Bridge between Deno ops and a live [`LoaderSession`].
///
/// The session is held behind a mutex so async ops can access it across JS await
/// points. Attach before running user scripts; take back afterward.
#[derive(Clone)]
pub struct LoaderSessionBridge {
    session: Arc<Mutex<Option<StoredSession>>>,
}

impl LoaderSessionBridge {
    pub fn new() -> Self {
        Self {
            session: Arc::new(Mutex::new(None)),
        }
    }

    pub fn attach(session: DynLoaderSession) -> Self {
        Self {
            session: Arc::new(Mutex::new(Some(StoredSession::Dyn(session)))),
        }
    }

    pub fn attach_fs(session: FsLoaderSession) -> Self {
        Self {
            session: Arc::new(Mutex::new(Some(StoredSession::Fs(session)))),
        }
    }

    pub async fn take_session(&self) -> Result<DynLoaderSession, RuntimeError> {
        let mut guard = self.session.lock().await;
        match guard.take() {
            Some(StoredSession::Dyn(session)) => Ok(session),
            Some(StoredSession::Fs(_)) => Err(RuntimeError::from(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "use take_fs_session for FsLoaderSession",
            ))),
            None => Err(RuntimeError::from(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "loader session not attached",
            ))),
        }
    }

    pub async fn take_fs_session(&self) -> Result<FsLoaderSession, RuntimeError> {
        let mut guard = self.session.lock().await;
        match guard.take() {
            Some(StoredSession::Fs(session)) => Ok(session),
            Some(StoredSession::Dyn(_)) => Err(RuntimeError::from(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "expected FsLoaderSession",
            ))),
            None => Err(RuntimeError::from(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "loader session not attached",
            ))),
        }
    }

    async fn with_session<F, T>(&self, f: F) -> Result<T, RuntimeError>
    where
        F: FnOnce(&mut dyn LoaderSession) -> T,
    {
        let mut guard = self.session.lock().await;
        let session = guard.as_mut().ok_or_else(|| {
            RuntimeError::from(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "loader session not attached",
            ))
        })?;
        Ok(f(session.as_trait()))
    }

    pub async fn current_pagination(&self) -> Result<Pagination, RuntimeError> {
        self.with_session(|session| session.current_pagination().clone())
            .await
    }

    pub async fn add_page(&self, pagination: Pagination) -> Result<(), RuntimeError> {
        self.with_session(|session| session.add_page(pagination))
            .await
    }

    pub async fn add_child_page(
        &self,
        key: &str,
        kind: PaginationKind,
    ) -> Result<(), RuntimeError> {
        self.with_session(|session| session.add_child_page(key, kind))
            .await
    }

    pub async fn add_item(&self, spec: ItemSpecJs, data: Bytes) -> Result<(), RuntimeError> {
        let spec = spec.into_item_spec();
        let mut guard = self.session.lock().await;
        let session = guard.as_mut().ok_or_else(|| {
            RuntimeError::from(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "loader session not attached",
            ))
        })?;

        session
            .as_trait()
            .add_item(spec, data)
            .await
            .map_err(map_retryable_reason)?;
        Ok(())
    }

    pub async fn event(
        &self,
        level: SessionEventLevel,
        message: String,
        properties: serde_json::Value,
    ) -> Result<(), RuntimeError> {
        self.with_session(|session| session.event(level, &message, properties))
            .await
    }
}

impl Default for LoaderSessionBridge {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct ItemSpecJs {
    pub id: String,
    pub item_group: String,
    pub source_key: String,
    #[serde(default)]
    pub content_type: Option<String>,
    #[serde(default)]
    pub properties: serde_json::Value,
}

impl ItemSpecJs {
    pub fn into_item_spec(self) -> ItemSpec {
        ItemSpec {
            id: self.id,
            item_group: meada_loader::ItemGroup::new(self.item_group),
            source_key: self.source_key,
            content_type: self.content_type,
            properties: if self.properties.is_null() {
                serde_json::json!({})
            } else {
                self.properties
            },
        }
    }
}

fn map_retryable_reason(reason: meada_loader::RetryableReason) -> RuntimeError {
    RuntimeError::from(std::io::Error::new(
        std::io::ErrorKind::Other,
        reason.to_string(),
    ))
}
