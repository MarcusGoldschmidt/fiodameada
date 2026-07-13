use std::path::PathBuf;
use std::sync::Arc;

use clap::Parser;
use meada_api::{DEFAULT_DATA_DIR, connect_db};
use meada_server::serve::{HttpServer, ServeOptions};
use meada_storage::FilesystemStorage;
use meada_telemetry;

#[derive(Parser)]
#[command(name = "meada-server", about = "Fio da Meada — HTTP API and web UI")]
struct Args {
    /// Directory with persisted `db/` and `blobs/` from `meada run`
    #[arg(long, default_value = DEFAULT_DATA_DIR)]
    data_dir: PathBuf,

    #[arg(long, default_value = "127.0.0.1")]
    host: String,

    #[arg(long, default_value_t = 8787)]
    port: u16,

    /// Serve API only (no embedded frontend)
    #[arg(long)]
    api_only: bool,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _telemetry = meada_telemetry::init("meada-server")?;

    let args = Args::parse();
    let db = Arc::new(connect_db(&args.data_dir).await?);
    let blobs = args.data_dir.join("blobs");
    std::fs::create_dir_all(&blobs)?;
    let storage: Arc<dyn meada_storage::StorageService> =
        Arc::new(FilesystemStorage::new(blobs));
    let server = HttpServer::start(
        db,
        storage,
        ServeOptions {
            host: args.host,
            port: args.port,
            api_only: args.api_only,
        },
    )
    .await?;

    tracing::info!(
        addr = %server.addr(),
        api_only = args.api_only,
        "meada-server listening"
    );

    server.wait().await
}
