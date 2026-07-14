use std::sync::Arc;

use meada::DB;
use meada_mcp::MeadaMcpServer;
use meada_storage::StorageService;
use rmcp::transport::streamable_http_server::{
    session::local::LocalSessionManager, tower::StreamableHttpService,
};

pub fn service(
    db: Arc<DB>,
    storage: Arc<dyn StorageService>,
) -> StreamableHttpService<MeadaMcpServer, LocalSessionManager> {
    StreamableHttpService::new(
        move || Ok(MeadaMcpServer::new(db.clone(), storage.clone())),
        Arc::new(LocalSessionManager::default()),
        Default::default(),
    )
}
