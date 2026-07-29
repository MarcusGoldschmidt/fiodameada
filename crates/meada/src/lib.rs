use std::sync::Arc;

pub use meada_bus as bus;
pub use meada_db as db;
pub use meada_storage as storage;

pub mod core {
    pub use meada_core::*;
}

pub use meada_bus::{
    AsyncConsumer, Bus, BusBackend, BusConfig, Consumer, FnConsumer, Message, MessageBus, Packet,
};
pub use meada_db::{DB, DbConfig};
pub use meada_storage::{StorageConfig, StorageService};
pub use meada_worker::{WorkerConfig, WorkerContext, register_worker_consumers};

#[derive(Debug, Clone)]
pub struct MeadaConfig {
    pub db: DbConfig,
    pub bus: BusConfig,
    pub storage: StorageConfig,
}

impl Default for MeadaConfig {
    fn default() -> Self {
        Self {
            db: DbConfig::memory(),
            bus: BusConfig::memory(1024),
            storage: StorageConfig::Memory,
        }
    }
}

impl MeadaConfig {
    pub fn memory() -> Self {
        Self::default()
    }

    pub fn iggy(iggy_config: bus::IggyBusConfig) -> Self {
        Self {
            bus: BusConfig::iggy(iggy_config),
            ..Self::default()
        }
    }

    pub async fn build(self) -> anyhow::Result<Meada> {
        Meada::from_config(self).await
    }
}

pub struct Meada {
    pub db: Arc<DB>,
    pub bus: Bus,
    pub storage: Arc<dyn StorageService>,
}

impl Meada {
    pub async fn from_config(config: MeadaConfig) -> anyhow::Result<Self> {
        let db = Arc::new(meada_db::connect(&config.db).await?);

        let storage = meada_storage::build(config.storage)?;

        let workers = config.bus.workers;

        let bus = match config.bus.backend {
            BusBackend::Memory { capacity } => Bus::Memory(
                bus::MemoryBus::new(capacity, workers).with_db(
                    db.clone(),
                    bus::DbJobConfig {
                        poll_interval: std::time::Duration::from_millis(10),
                        ..Default::default()
                    },
                ),
            ),
            BusBackend::Iggy(iggy_config) => {
                Bus::Iggy(bus::IggyBus::connect(iggy_config, workers).await?)
            }
            BusBackend::Surreal(surreal_config) => {
                Bus::Surreal(bus::SurrealBus::new(db.clone(), surreal_config, workers))
            }
        };

        Ok(Self { db, bus, storage })
    }

    pub async fn register_consumer<T, C>(&self, consumer: C) -> anyhow::Result<()>
    where
        T: Message + 'static,
        C: Consumer<T> + 'static,
    {
        self.bus.register_consumer::<T, C>(consumer).await
    }

    pub async fn register_workers(&self, config: WorkerConfig) -> anyhow::Result<()> {
        let ctx = WorkerContext::new(self.db.clone(), self.storage.clone(), config);
        register_worker_consumers(&self.bus, ctx).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn memory_bus_register_workers_succeeds() {
        let meada = MeadaConfig::default().build().await.unwrap();

        meada
            .register_workers(WorkerConfig::default())
            .await
            .unwrap();
    }

    #[test]
    fn default_config_uses_memory_backends() {
        let config = MeadaConfig::default();

        assert!(matches!(config.bus.backend, bus::BusBackend::Memory { .. }));
        assert!(matches!(config.storage, StorageConfig::Memory));
        assert!(matches!(config.db.backend, meada_db::DbBackend::Memory));
    }
}
