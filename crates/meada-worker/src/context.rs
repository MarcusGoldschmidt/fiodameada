use std::sync::Arc;

use meada_bus::Bus;
use meada_db::DB;
use meada_storage::StorageService;

#[derive(Debug, Clone)]
pub struct WorkerConfig {
    pub inline_threshold: u64,
    pub default_max_attempts: i64,
    pub session_events: meada_core::SessionEventsConfig,
}

impl Default for WorkerConfig {
    fn default() -> Self {
        Self {
            inline_threshold: 10 << 20, // 10MB
            default_max_attempts: 3,
            session_events: meada_core::SessionEventsConfig::default(),
        }
    }
}

#[derive(Clone)]
pub struct WorkerContext {
    pub db: Arc<DB>,
    pub storage: Arc<dyn StorageService>,
    pub config: WorkerConfig,
}

impl WorkerContext {
    pub fn new(db: Arc<DB>, storage: Arc<dyn StorageService>, config: WorkerConfig) -> Self {
        Self {
            db,
            storage,
            config,
        }
    }
}

pub async fn register_worker_consumers(bus: &Bus, ctx: WorkerContext) -> anyhow::Result<()> {
    bus.register_async_consumer(crate::consumers::StartLoaderRunConsumer::new(ctx.clone()))
        .await?;
    bus.register_async_consumer(crate::consumers::LoadPaginationConsumer::new(ctx.clone()))
        .await?;
    bus.register_async_consumer(crate::consumers::DispatchEvidenceConsumer::new(ctx.clone()))
        .await?;
    bus.register_async_consumer(crate::consumers::RunExtractorConsumer::new(ctx.clone()))
        .await?;
    bus.register_async_consumer(crate::consumers::IndexEmbeddingsConsumer::new(ctx.clone()))
        .await?;
    bus.register_async_consumer(crate::consumers::ExtractEntitiesConsumer::new(ctx.clone()))
        .await?;
    bus.register_async_consumer(crate::consumers::ExtractRelationsConsumer::new(ctx.clone()))
        .await?;
    bus.register_async_consumer(crate::consumers::UpdateGraphConsumer::new(ctx))
        .await?;
    Ok(())
}
