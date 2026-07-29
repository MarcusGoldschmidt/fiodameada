use crate::embedded_schema::SCHEMA;
use crate::quiet_stdout::StdoutGuard;
use crate::{DB, DbBackend, DbConfig};
use anyhow::Context;
use surrealdb::opt::auth::Root;

#[tracing::instrument(skip(config))]
pub async fn connect(config: &DbConfig) -> anyhow::Result<DB> {
    let db = match &config.backend {
        DbBackend::Memory => surrealdb::engine::any::connect("mem://")
            .await
            .context("failed to open in-memory SurrealDB")?,
        DbBackend::Filesystem(path) => {
            let endpoint = format!("surrealkv://{}", path.display());
            surrealdb::engine::any::connect(endpoint.as_str())
                .await
                .with_context(|| format!("failed to open SurrealDB at {endpoint}"))?
        }
        DbBackend::Remote {
            url,
            username,
            password,
        } => {
            let db = surrealdb::engine::any::connect(url.as_str())
                .await
                .with_context(|| format!("failed to connect to SurrealDB at {url}"))?;

            if let (Some(username), Some(password)) = (username, password) {
                db.signin(Root {
                    username: username.clone(),
                    password: password.clone(),
                })
                .await
                .context("failed to sign in to remote SurrealDB")?;
            }

            db
        }
    };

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
    crate::root_evidence_backfill::backfill_root_evidence_ids(&db).await?;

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
