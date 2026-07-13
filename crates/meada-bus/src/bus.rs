use crate::iggy::IggyBus;
use crate::memory::MemoryBus;
use crate::message::{AsyncConsumer, Consumer, Message};
use crate::surreal::SurrealBus;

pub enum Bus {
    Memory(MemoryBus),
    Iggy(IggyBus),
    Surreal(SurrealBus),
}

impl Bus {
    pub async fn register_consumer<T, C>(&self, consumer: C) -> anyhow::Result<()>
    where
        T: Message + 'static,
        C: Consumer<T> + 'static,
    {
        match self {
            Bus::Memory(bus) => bus.register_consumer(consumer).await,
            Bus::Iggy(bus) => bus.register_consumer(consumer).await,
            Bus::Surreal(bus) => bus.register_consumer(consumer).await,
        }
    }

    pub async fn register_async_consumer<T, C>(&self, consumer: C) -> anyhow::Result<()>
    where
        T: Message + 'static,
        C: AsyncConsumer<T> + 'static,
    {
        match self {
            Bus::Memory(bus) => bus.register_async_consumer(consumer).await,
            Bus::Surreal(bus) => bus.register_async_consumer(consumer).await,
            Bus::Iggy(_) => {
                anyhow::bail!("async consumers are only supported on SurrealBus and MemoryBus")
            }
        }
    }
}

#[async_trait::async_trait]
impl MessageBus for Bus {
    async fn publish<T: Message>(&self, msg: T) -> anyhow::Result<()> {
        match self {
            Bus::Memory(bus) => bus.publish(msg).await,
            Bus::Iggy(bus) => bus.publish(msg).await,
            Bus::Surreal(bus) => bus.publish(msg).await,
        }
    }

    async fn publish_batch<T: Message>(&self, msgs: Vec<T>) -> anyhow::Result<()> {
        match self {
            Bus::Memory(bus) => bus.publish_batch(msgs).await,
            Bus::Iggy(bus) => bus.publish_batch(msgs).await,
            Bus::Surreal(bus) => bus.publish_batch(msgs).await,
        }
    }
}

#[async_trait::async_trait]
pub trait MessageBus: Send + Sync {
    async fn publish<T: Message>(&self, msg: T) -> anyhow::Result<()>;

    async fn publish_batch<T: Message>(&self, msgs: Vec<T>) -> anyhow::Result<()>;
}
