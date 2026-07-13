use crate::bus::MessageBus;
use crate::envelope::Envelope;
use crate::message::{Consumer, Message};
use anyhow::{Context, anyhow};
use futures_util::StreamExt;
use iggy::prelude::{
    Client, DEFAULT_ROOT_PASSWORD, DEFAULT_ROOT_USERNAME, DirectConfig, IggyClient, IggyConsumer,
    IggyDuration, IggyExpiry, IggyMessage, IggyProducer, MaxTopicSize, Partitioning,
    PollingStrategy,
};
use std::collections::HashMap;
use std::marker::PhantomData;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, RwLock};
use tokio::task::JoinHandle;

const IGGY_POLL_TIMEOUT: Duration = Duration::from_millis(5);

#[derive(Debug, Clone)]
pub struct IggyBusConfig {
    /// Connection string completa, ex: `iggy://user:secret@127.0.0.1:8090`.
    /// Quando presente, tem prioridade sobre `broker_addresses`.
    pub connection_string: Option<String>,
    pub broker_addresses: Vec<String>,
    pub stream: String,
    pub topic_prefix: String,
    pub consumer_group: String,
    pub partitions: u32,
}

impl Default for IggyBusConfig {
    fn default() -> Self {
        Self {
            connection_string: None,
            broker_addresses: vec!["127.0.0.1:8090".to_string()],
            stream: "meada".to_string(),
            topic_prefix: String::new(),
            consumer_group: "meada".to_string(),
            partitions: 1,
        }
    }
}

impl IggyBusConfig {
    pub fn resolved_connection_string(&self) -> anyhow::Result<String> {
        if let Some(connection_string) = &self.connection_string {
            return Ok(connection_string.clone());
        }

        let address = self.broker_addresses.first().context(
            "iggy bus config requires a connection_string or at least one broker address",
        )?;

        Ok(format!(
            "iggy://{DEFAULT_ROOT_USERNAME}:{DEFAULT_ROOT_PASSWORD}@{address}"
        ))
    }
}

/// Resolve o nome do topic no Iggy a partir do topic lógico da mensagem.
///
/// O Iggy não aceita `.` em nomes, então o topic lógico (`fetch.evidence`)
/// vira `fetch_evidence`. O topic original é preservado dentro do `Envelope`.
pub fn resolve_iggy_topic(prefix: &str, logical_topic: &str) -> String {
    let name = if prefix.is_empty() {
        logical_topic.to_string()
    } else {
        format!("{prefix}.{logical_topic}")
    };

    name.replace('.', "_")
}

#[async_trait::async_trait]
trait IggyTopicHandler: Send + Sync {
    async fn poll_and_process(&self) -> bool;
}

struct IggySyncHandler<T, C> {
    consumer: C,
    iggy_consumer: Mutex<IggyConsumer>,
    _phantom: PhantomData<T>,
}

#[async_trait::async_trait]
impl<T, C> IggyTopicHandler for IggySyncHandler<T, C>
where
    T: Message + 'static,
    C: Consumer<T> + 'static,
{
    async fn poll_and_process(&self) -> bool {
        let received = {
            let mut iggy_consumer = self.iggy_consumer.lock().await;
            match tokio::time::timeout(IGGY_POLL_TIMEOUT, iggy_consumer.next()).await {
                Ok(Some(result)) => result,
                Ok(None) | Err(_) => return false,
            }
        };

        let received = match received {
            Ok(received) => received,
            Err(_) => return false,
        };

        let envelope = match Envelope::from_bytes(&received.message.payload) {
            Ok(envelope) => envelope,
            Err(_) => return true,
        };

        let packet = match envelope.into_packet::<T>() {
            Ok(packet) => packet,
            Err(_) => return true,
        };

        let _ = self.consumer.consume(packet);

        true
    }
}

#[derive(Clone)]
pub struct IggyBus {
    inner: Arc<IggyBusInner>,
}

struct IggyBusInner {
    client: IggyClient,
    config: IggyBusConfig,
    workers: usize,
    producers: RwLock<HashMap<String, Arc<IggyProducer>>>,
    handlers: Arc<Mutex<HashMap<String, Arc<dyn IggyTopicHandler>>>>,
    worker_handles: Mutex<Vec<JoinHandle<()>>>,
}

impl std::fmt::Debug for IggyBus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IggyBus")
            .field("config", &self.inner.config)
            .field("workers", &self.inner.workers)
            .finish_non_exhaustive()
    }
}

impl Drop for IggyBus {
    fn drop(&mut self) {
        if let Ok(handles) = self.inner.worker_handles.try_lock() {
            for handle in handles.iter() {
                handle.abort();
            }
        }
    }
}

impl IggyBus {
    pub async fn connect(config: IggyBusConfig, workers: usize) -> anyhow::Result<Self> {
        let connection_string = config.resolved_connection_string()?;

        let client = IggyClient::from_connection_string(&connection_string)
            .map_err(|error| anyhow!("failed to build iggy client: {error}"))?;

        client
            .connect()
            .await
            .map_err(|error| anyhow!("failed to connect to iggy broker: {error}"))?;

        Ok(Self {
            inner: Arc::new(IggyBusInner {
                client,
                config,
                workers,
                producers: RwLock::new(HashMap::new()),
                handlers: Arc::new(Mutex::new(HashMap::new())),
                worker_handles: Mutex::new(Vec::new()),
            }),
        })
    }

    pub fn config(&self) -> &IggyBusConfig {
        &self.inner.config
    }

    pub async fn register_consumer<T, C>(&self, consumer: C) -> anyhow::Result<()>
    where
        T: Message + 'static,
        C: Consumer<T> + 'static,
    {
        let topic = T::topic().to_string();
        let iggy_topic = resolve_iggy_topic(&self.inner.config.topic_prefix, &topic);

        {
            let handlers = self.inner.handlers.lock().await;
            if handlers.contains_key(&topic) {
                anyhow::bail!("a consumer is already registered for topic {topic}");
            }
        }

        self.producer_for(&iggy_topic).await?;

        let mut iggy_consumer = self
            .inner
            .client
            .consumer_group(
                &self.inner.config.consumer_group,
                &self.inner.config.stream,
                &iggy_topic,
            )
            .map_err(|error| {
                anyhow!("failed to build iggy consumer for topic {iggy_topic}: {error}")
            })?
            .create_consumer_group_if_not_exists()
            .auto_join_consumer_group()
            .polling_strategy(PollingStrategy::next())
            .poll_interval(IggyDuration::from_str("5ms").map_err(|error| anyhow!("{error}"))?)
            .build();

        iggy_consumer.init().await.map_err(|error| {
            anyhow!("failed to init iggy consumer for topic {iggy_topic}: {error}")
        })?;

        {
            let mut handlers = self.inner.handlers.lock().await;
            handlers.insert(
                topic,
                Arc::new(IggySyncHandler::<T, C> {
                    consumer,
                    iggy_consumer: Mutex::new(iggy_consumer),
                    _phantom: PhantomData,
                }),
            );
        }

        self.ensure_worker_pool().await;

        Ok(())
    }

    async fn ensure_worker_pool(&self) {
        let mut handles = self.inner.worker_handles.lock().await;

        if !handles.is_empty() {
            return;
        }

        let worker_count = self.inner.workers.max(1);
        let poll_interval = Duration::from_millis(5);
        let handlers = self.inner.handlers.clone();

        for index in 0..worker_count {
            let handlers = handlers.clone();

            handles.push(tokio::spawn(async move {
                iggy_worker_loop(handlers, poll_interval, index).await;
            }));
        }
    }

    async fn producer_for(&self, iggy_topic: &str) -> anyhow::Result<Arc<IggyProducer>> {
        {
            let producers = self.inner.producers.read().await;

            if let Some(producer) = producers.get(iggy_topic) {
                return Ok(producer.clone());
            }
        }

        let mut producers = self.inner.producers.write().await;

        if let Some(producer) = producers.get(iggy_topic) {
            return Ok(producer.clone());
        }

        let producer = self
            .inner
            .client
            .producer(&self.inner.config.stream, iggy_topic)
            .map_err(|error| anyhow!("failed to build iggy producer for topic {iggy_topic}: {error}"))?
            .direct(DirectConfig::builder().build())
            .partitioning(Partitioning::balanced())
            .create_stream_if_not_exists()
            .create_topic_if_not_exists(
                self.inner.config.partitions.max(1),
                None,
                IggyExpiry::ServerDefault,
                MaxTopicSize::ServerDefault,
            )
            .build();

        producer.init().await.map_err(|error| {
            anyhow!("failed to init iggy producer for topic {iggy_topic}: {error}")
        })?;

        let producer = Arc::new(producer);
        producers.insert(iggy_topic.to_string(), producer.clone());

        Ok(producer)
    }

    async fn publish_envelopes(&self, topic: &str, envelopes: Vec<Envelope>) -> anyhow::Result<()> {
        let iggy_topic = resolve_iggy_topic(&self.inner.config.topic_prefix, topic);
        let producer = self.producer_for(&iggy_topic).await?;

        let messages = envelopes
            .into_iter()
            .map(|envelope| envelope.to_bytes().map(IggyMessage::from))
            .collect::<anyhow::Result<Vec<_>>>()?;

        producer
            .send(messages)
            .await
            .map_err(|error| anyhow!("failed to publish to iggy topic {iggy_topic}: {error}"))?;

        Ok(())
    }
}

async fn iggy_worker_loop(
    handlers: Arc<Mutex<HashMap<String, Arc<dyn IggyTopicHandler>>>>,
    poll_interval: Duration,
    start_offset: usize,
) {
    let mut offset = start_offset;

    loop {
        let topics: Vec<String> = {
            let guard = handlers.lock().await;
            let mut topics: Vec<_> = guard.keys().cloned().collect();
            topics.sort();
            topics
        };

        if topics.is_empty() {
            tokio::time::sleep(poll_interval).await;
            continue;
        }

        let mut processed = false;

        for i in 0..topics.len() {
            let topic = &topics[(offset + i) % topics.len()];
            let handler = {
                let guard = handlers.lock().await;
                guard.get(topic).cloned()
            };

            if let Some(handler) = handler
                && handler.poll_and_process().await
            {
                offset = (offset + i + 1) % topics.len();
                processed = true;
                break;
            }
        }

        if !processed {
            tokio::time::sleep(poll_interval).await;
        }
    }
}

#[async_trait::async_trait]
impl MessageBus for IggyBus {
    async fn publish<T: Message>(&self, msg: T) -> anyhow::Result<()> {
        let envelope = Envelope::from_msg(msg)?;

        self.publish_envelopes(T::topic(), vec![envelope]).await
    }

    async fn publish_batch<T: Message>(&self, msgs: Vec<T>) -> anyhow::Result<()> {
        if msgs.is_empty() {
            return Ok(());
        }

        let envelopes = msgs
            .into_iter()
            .map(Envelope::from_msg)
            .collect::<anyhow::Result<Vec<_>>>()?;

        self.publish_envelopes(T::topic(), envelopes).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_topic_without_prefix() {
        assert_eq!(resolve_iggy_topic("", "fetch.evidence"), "fetch_evidence");
    }

    #[test]
    fn resolves_topic_with_prefix() {
        assert_eq!(
            resolve_iggy_topic("meada", "fetch.evidence"),
            "meada_fetch_evidence"
        );
    }

    #[test]
    fn connection_string_prefers_explicit_value() {
        let config = IggyBusConfig {
            connection_string: Some("iggy://user:secret@iggy.local:9999".to_string()),
            ..Default::default()
        };

        assert_eq!(
            config.resolved_connection_string().unwrap(),
            "iggy://user:secret@iggy.local:9999"
        );
    }

    #[test]
    fn connection_string_falls_back_to_first_broker_address() {
        let config = IggyBusConfig {
            broker_addresses: vec!["10.0.0.1:8090".to_string(), "10.0.0.2:8090".to_string()],
            ..Default::default()
        };

        assert_eq!(
            config.resolved_connection_string().unwrap(),
            format!("iggy://{DEFAULT_ROOT_USERNAME}:{DEFAULT_ROOT_PASSWORD}@10.0.0.1:8090")
        );
    }

    #[test]
    fn connection_string_requires_at_least_one_source() {
        let config = IggyBusConfig {
            broker_addresses: vec![],
            ..Default::default()
        };

        assert!(config.resolved_connection_string().is_err());
    }
}
