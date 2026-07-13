use std::path::Path;
use std::sync::Arc;

use anyhow::Context;
use clap::Parser;
use meada::DB;
use meada_server::serve::{HttpServer, ServeOptions};
use meada_storage::FilesystemStorage;

#[derive(Parser, Clone, Default)]
pub struct HttpServeArgs {
    /// Disable HTTP server for web UI monitoring
    #[arg(long)]
    pub no_serve_ui: bool,

    #[arg(long, default_value = "127.0.0.1")]
    pub host: String,

    #[arg(long, default_value_t = 8787)]
    pub port: u16,
}

impl HttpServeArgs {
    pub fn enabled(&self) -> bool {
        !self.no_serve_ui
    }

    pub async fn start(&self, db: Arc<DB>, data_dir: &Path) -> anyhow::Result<Option<HttpServer>> {
        if !self.enabled() {
            return Ok(None);
        }

        let blobs = data_dir.join("blobs");
        std::fs::create_dir_all(&blobs)?;
        let storage: Arc<dyn meada_storage::StorageService> =
            Arc::new(FilesystemStorage::new(blobs));

        let server = HttpServer::start(
            db,
            storage,
            ServeOptions {
                host: self.host.clone(),
                port: self.port,
                api_only: false,
            },
        )
        .await
        .with_context(|| {
            format!(
                "failed to start web UI on {}:{} — try --port or --no-serve-ui",
                self.host, self.port
            )
        })?;

        eprintln!("web UI: {}", server.url());
        Ok(Some(server))
    }

    pub async fn shutdown(server: Option<HttpServer>) {
        if let Some(server) = server {
            server.shutdown().await;
        }
    }
}

pub async fn wait_for_shutdown() -> anyhow::Result<()> {
    crate::signals::ShutdownSignals::new()?.recv().await;
    Ok(())
}
