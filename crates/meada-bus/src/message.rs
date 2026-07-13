use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::marker::PhantomData;

pub use meada_core::RuntimeError as ConsumerError;

pub trait Message: Serialize + DeserializeOwned + Send + Sync {
    fn topic() -> &'static str;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(bound(serialize = "T: Serialize", deserialize = "T: DeserializeOwned"))]
pub struct Packet<T: Message> {
    pub id: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub data: T,
    pub headers: HashMap<String, String>,
}

impl<T: Message> Packet<T> {
    pub fn topic(&self) -> &'static str {
        T::topic()
    }
}

pub trait Consumer<T: Message>: Send + Sync {
    fn consume(&self, packet: Packet<T>) -> Result<(), meada_core::RuntimeError>;
}

#[async_trait::async_trait]
pub trait AsyncConsumer<T: Message>: Send + Sync {
    async fn consume(&self, packet: Packet<T>) -> Result<(), meada_core::RuntimeError>;
}

#[derive(Clone)]
pub struct FnConsumer<T, F>
where
    T: Message,
    F: Fn(Packet<T>) -> Result<(), meada_core::RuntimeError> + Send + Sync,
{
    handler: F,
    _marker: PhantomData<T>,
}

impl<T, F> FnConsumer<T, F>
where
    T: Message,
    F: Fn(Packet<T>) -> Result<(), meada_core::RuntimeError> + Send + Sync,
{
    pub fn new(handler: F) -> Self {
        Self {
            handler,
            _marker: PhantomData,
        }
    }
}

impl<T, F> Consumer<T> for FnConsumer<T, F>
where
    T: Message,
    F: Fn(Packet<T>) -> Result<(), meada_core::RuntimeError> + Send + Sync,
{
    fn consume(&self, packet: Packet<T>) -> Result<(), meada_core::RuntimeError> {
        (self.handler)(packet)
    }
}
