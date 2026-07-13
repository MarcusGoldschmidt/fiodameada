use std::sync::Arc;

use meada::DB;
use meada_db::{DbConfig, connect};
use meada_server::serve::{HttpServer, ServeOptions};
use meada_storage::FilesystemStorage;

async fn test_db() -> Arc<DB> {
    Arc::new(connect(&DbConfig::memory()).await.unwrap())
}

#[tokio::test]
async fn http_server_starts_and_shuts_down() {
    let db = test_db().await;
    let storage: Arc<dyn meada_storage::StorageService> =
        Arc::new(FilesystemStorage::new_temp().unwrap());
    let server = HttpServer::start(
        db,
        storage,
        ServeOptions {
            host: "127.0.0.1".to_string(),
            port: 0,
            api_only: true,
        },
    )
    .await
    .unwrap();

    assert!(server.addr().port() > 0);
    server.shutdown().await;
}
