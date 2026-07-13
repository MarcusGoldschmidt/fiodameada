use crate::embedded_schema::SCHEMA;
use crate::quiet_stdout::StdoutGuard;
use crate::{DB, DbConfig};
use anyhow::Context;

#[tracing::instrument(skip(config))]
pub async fn connect(config: &DbConfig) -> anyhow::Result<DB> {
    let endpoint = match &config.path {
        Some(path) => format!("surrealkv://{}", path.display()),
        None => "mem://".to_string(),
    };

    let db = surrealdb::engine::any::connect(endpoint.as_str())
        .await
        .with_context(|| format!("failed to open SurrealDB at {endpoint}"))?;

    db.use_ns(&config.namespace)
        .use_db(&config.database)
        .await
        .with_context(|| {
            format!(
                "failed to select namespace {} / database {}",
                config.namespace, config.database
            )
        })?;

    sync_schema(&db, config.quiet_sync).await?;

    Ok(db)
}

async fn sync_schema(db: &DB, quiet: bool) -> anyhow::Result<()> {
    let _quiet = if quiet {
        Some(StdoutGuard::new().context("failed to silence stdout during schema sync")?)
    } else {
        None
    };

    surrealkit::Sync::embedded(SCHEMA)
        .run(db)
        .await
        .context("failed to sync embedded schema")
}
