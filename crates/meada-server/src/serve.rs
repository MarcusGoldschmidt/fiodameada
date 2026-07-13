use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::Context;
use axum::Router;
use meada::DB;
use meada_storage::StorageService;
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;

use crate::app;

#[derive(Debug, Clone)]
pub struct ServeOptions {
    pub host: String,
    pub port: u16,
    pub api_only: bool,
}

pub struct HttpServer {
    addr: SocketAddr,
    shutdown: Option<tokio::sync::oneshot::Sender<()>>,
    join: JoinHandle<anyhow::Result<()>>,
}

impl HttpServer {
    pub async fn start(
        db: Arc<DB>,
        storage: Arc<dyn StorageService>,
        opts: ServeOptions,
    ) -> anyhow::Result<Self> {
        let router = build_router(db, storage, opts.api_only);

        let addr: SocketAddr = format!("{}:{}", opts.host, opts.port)
            .parse()
            .context("invalid host:port")?;
        let listener = TcpListener::bind(addr)
            .await
            .with_context(|| format!("failed to bind {addr}"))?;
        let addr = listener.local_addr()?;

        let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();
        let join = tokio::spawn(async move {
            axum::serve(listener, router)
                .with_graceful_shutdown(async {
                    shutdown_rx.await.ok();
                })
                .await
                .context("server error")?;
            Ok(())
        });

        Ok(Self {
            addr,
            shutdown: Some(shutdown_tx),
            join,
        })
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn url(&self) -> String {
        format!("http://{}/", self.addr)
    }

    pub async fn shutdown(mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
        let _ = self.join.await;
    }

    pub async fn wait(self) -> anyhow::Result<()> {
        self.join.await.context("server task panicked")?
    }
}

fn build_router(db: Arc<DB>, storage: Arc<dyn StorageService>, api_only: bool) -> Router {
    app(db, storage, api_only)
        .layer(TraceLayer::new_for_http())
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        )
}
