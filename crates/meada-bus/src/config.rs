use crate::iggy::IggyBusConfig;
use crate::surreal::SurrealBusConfig;

pub fn default_workers() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .max(1)
}

#[derive(Debug, Clone)]
pub struct BusConfig {
    pub workers: usize,
    pub backend: BusBackend,
}

#[derive(Debug, Clone)]
pub enum BusBackend {
    Memory { capacity: usize },
    Iggy(IggyBusConfig),
    Surreal(SurrealBusConfig),
}

impl Default for BusConfig {
    fn default() -> Self {
        Self {
            workers: default_workers(),
            backend: BusBackend::Memory { capacity: 1024 },
        }
    }
}

impl BusConfig {
    pub fn memory(capacity: usize) -> Self {
        Self {
            workers: default_workers(),
            backend: BusBackend::Memory { capacity },
        }
    }

    pub fn iggy(config: IggyBusConfig) -> Self {
        Self {
            workers: default_workers(),
            backend: BusBackend::Iggy(config),
        }
    }

    pub fn surreal(config: SurrealBusConfig) -> Self {
        Self {
            workers: default_workers(),
            backend: BusBackend::Surreal(config),
        }
    }
}
