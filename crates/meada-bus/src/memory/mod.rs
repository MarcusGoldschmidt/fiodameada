use crate::bus::MessageBus;
use crate::db_workers::{DbJobConfig, DbJobRuntime};
use crate::envelope::Envelope;
use crate::message::{AsyncConsumer, Consumer, Message, Packet};
use anyhow::{Context, anyhow};
use meada_db::DB;
use std::collections::{HashMap, VecDeque};
use std::marker::PhantomData;
use std::sync::Arc;
use tokio::sync::{Mutex, Notify, RwLock, broadcast};
use tokio::task::JoinHandle;

struct TopicQueue {
    tx: broadcast::Sender<Envelope>,
    _keep_alive: broadcast::Receiver<Envelope>,
}

struct InMemoryHandler {
    queue: Arc<Mutex<VecDeque<Envelope>>>,
    notify: Arc<Notify>,
}

#[derive(Clone)]
pub struct MemoryBus {
    inner: Arc<MemoryBusInner>,
}

struct MemoryBusInner {
    capacity: usize,
    workers: usize,
    topics: RwLock<HashMap<String, Arc<TopicQueue>>>,
    handlers: RwLock<HashMap<String, InMemoryHandler>>,
    handler_handles: Mutex<Vec<JoinHandle<()>>>,
    db_jobs: Option<DbJobRuntime>,
}

impl std::fmt::Debug for MemoryBus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MemoryBus")
            .field("has_db", &self.inner.db_jobs.is_some())
            .finish_non_exhaustive()
    }
}

impl MemoryBus {
    pub fn new(capacity: usize, workers: usize) -> Self {
        Self {
            inner: Arc::new(MemoryBusInner {
                capacity: capacity.max(1),
                workers: workers.max(1),
                topics: RwLock::new(HashMap::new()),
                handlers: RwLock::new(HashMap::new()),
                handler_handles: Mutex::new(Vec::new()),
                db_jobs: None,
            }),
        }
    }

    pub fn with_db(mut self, db: Arc<DB>, config: DbJobConfig) -> Self {
        if let Some(inner) = Arc::get_mut(&mut self.inner) {
            inner.db_jobs = Some(DbJobRuntime::new(db, config, inner.workers));
        }

        self
    }

    pub async fn register_consumer<T, C>(&self, consumer: C) -> anyhow::Result<()>
    where
        T: Message + 'static,
        C: Consumer<T> + 'static,
    {
        if let Some(db_jobs) = &self.inner.db_jobs {
            return db_jobs.register_consumer(consumer).await;
        }

        let topic = T::topic().to_string();
        let handler = self.ensure_handler_queue(&topic).await?;
        let consumer = Arc::new(consumer);

        self.spawn_sync_workers::<T, C>(topic, handler, consumer)
            .await;

        Ok(())
    }

    pub async fn register_async_consumer<T, C>(&self, consumer: C) -> anyhow::Result<()>
    where
        T: Message + 'static,
        C: AsyncConsumer<T> + 'static,
    {
        if let Some(db_jobs) = &self.inner.db_jobs {
            return db_jobs.register_async_consumer(consumer).await;
        }

        let topic = T::topic().to_string();
        let handler = self.ensure_handler_queue(&topic).await?;
        let consumer = Arc::new(consumer);
        let worker_count = self.inner.workers;

        for _ in 0..worker_count {
            let queue = handler.queue.clone();
            let notify = handler.notify.clone();
            let consumer = Arc::clone(&consumer);

            let join_handle = tokio::spawn(async move {
                loop {
                    let envelope = {
                        let mut pending = queue.lock().await;
                        if let Some(envelope) = pending.pop_front() {
                            envelope
                        } else {
                            drop(pending);
                            notify.notified().await;
                            continue;
                        }
                    };

                    let packet = match envelope.into_packet::<T>() {
                        Ok(packet) => packet,
                        Err(_) => continue,
                    };

                    let _ = consumer.consume(packet).await;
                }
            });

            self.inner.handler_handles.lock().await.push(join_handle);
        }

        Ok(())
    }

    async fn ensure_handler_queue(&self, topic: &str) -> anyhow::Result<InMemoryHandler> {
        {
            let handlers = self.inner.handlers.read().await;
            if handlers.contains_key(topic) {
                anyhow::bail!("a consumer is already registered for topic {topic}");
            }
        }

        let handler = InMemoryHandler {
            queue: Arc::new(Mutex::new(VecDeque::new())),
            notify: Arc::new(Notify::new()),
        };

        let mut handlers = self.inner.handlers.write().await;
        handlers.insert(topic.to_string(), handler.clone());

        Ok(handler)
    }

    async fn spawn_sync_workers<T, C>(
        &self,
        topic: String,
        handler: InMemoryHandler,
        consumer: Arc<C>,
    ) where
        T: Message + 'static,
        C: Consumer<T> + 'static,
    {
        let worker_count = self.inner.workers;

        for _ in 0..worker_count {
            let topic = topic.clone();
            let queue = handler.queue.clone();
            let notify = handler.notify.clone();
            let consumer = Arc::clone(&consumer);

            let join_handle = tokio::spawn(async move {
                loop {
                    let envelope = {
                        let mut pending = queue.lock().await;
                        if let Some(envelope) = pending.pop_front() {
                            envelope
                        } else {
                            drop(pending);
                            notify.notified().await;
                            continue;
                        }
                    };

                    let _ = envelope
                        .into_packet::<T>()
                        .and_then(|packet| {
                            consumer.consume(packet).map_err(|error| {
                                anyhow!("consumer failed while processing topic {topic}: {error}")
                            })
                        });
                }
            });

            self.inner.handler_handles.lock().await.push(join_handle);
        }
    }

    async fn dispatch_to_handlers(&self, topic: &str, envelope: Envelope) {
        let handlers = self.inner.handlers.read().await;

        if let Some(handler) = handlers.get(topic) {
            let mut pending = handler.queue.lock().await;
            pending.push_back(envelope);
            handler.notify.notify_one();
        }
    }

    async fn get_or_create_topic(&self, topic: &str) -> Arc<TopicQueue> {
        {
            let topics = self.inner.topics.read().await;

            if let Some(queue) = topics.get(topic) {
                return queue.clone();
            }
        }

        let mut topics = self.inner.topics.write().await;

        if let Some(queue) = topics.get(topic) {
            return queue.clone();
        }

        let (tx, rx) = broadcast::channel(self.inner.capacity);

        let queue = Arc::new(TopicQueue {
            tx,
            _keep_alive: rx,
        });

        topics.insert(topic.to_string(), queue.clone());

        queue
    }

    async fn subscribe_topic(&self, topic: &str) -> anyhow::Result<broadcast::Receiver<Envelope>> {
        Ok(self.get_or_create_topic(topic).await.tx.subscribe())
    }

    pub async fn subscribe<T: Message>(&self, topic: &str) -> anyhow::Result<MemoryConsumer<T>> {
        let rx = self.subscribe_topic(topic).await?;

        Ok(MemoryConsumer {
            topic: topic.to_string(),
            rx,
            _marker: PhantomData,
        })
    }
}

impl Clone for InMemoryHandler {
    fn clone(&self) -> Self {
        Self {
            queue: Arc::clone(&self.queue),
            notify: Arc::clone(&self.notify),
        }
    }
}

#[async_trait::async_trait]
impl MessageBus for MemoryBus {
    async fn publish<T: Message>(&self, msg: T) -> anyhow::Result<()> {
        if let Some(db_jobs) = &self.inner.db_jobs {
            return db_jobs.publish(msg).await;
        }

        let topic = T::topic().to_string();
        let envelope = Envelope::from_msg(msg)?;

        let queue = self.get_or_create_topic(&topic).await;
        queue
            .tx
            .send(envelope.clone())
            .map_err(|_| anyhow!("memory topic {topic} is closed"))?;

        self.dispatch_to_handlers(&topic, envelope).await;

        Ok(())
    }

    async fn publish_batch<T: Message>(&self, msgs: Vec<T>) -> anyhow::Result<()> {
        for msg in msgs {
            self.publish(msg).await?;
        }

        Ok(())
    }
}

pub struct MemoryConsumer<T: Message> {
    topic: String,
    rx: broadcast::Receiver<Envelope>,
    _marker: PhantomData<T>,
}

impl<T: Message> MemoryConsumer<T> {
    pub async fn recv(&mut self) -> anyhow::Result<Option<Packet<T>>> {
        loop {
            match self.rx.recv().await {
                Ok(envelope) => {
                    let packet = envelope.into_packet::<T>().with_context(|| {
                        format!(
                            "failed to decode packet for memory consumer topic {}",
                            self.topic
                        )
                    })?;

                    return Ok(Some(packet));
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => return Ok(None),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bus::Bus;
    use crate::message::FnConsumer;
    use meada_core::{JobStatus, RuntimeError};
    use meada_db::DbConfig;
    use serde::{Deserialize, Serialize};
    use std::sync::{Arc, Mutex};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;
    use tokio::sync::oneshot;

    #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
    struct TestMessage {
        value: String,
    }

    impl Message for TestMessage {
        fn topic() -> &'static str {
            "test.message"
        }
    }

    #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
    struct DbTestMessage {
        case_id: String,
        value: String,
    }

    impl Message for DbTestMessage {
        fn topic() -> &'static str {
            "memory.db.test"
        }
    }

    fn case_id_payload(id: &surrealdb::types::RecordId) -> String {
        use surrealdb::types::{RecordIdKey, ToSql};

        let key = match &id.key {
            RecordIdKey::String(s) => s.clone(),
            RecordIdKey::Uuid(u) => u.to_string(),
            RecordIdKey::Number(n) => n.to_string(),
            _ => return id.to_sql(),
        };
        format!("{}:{}", id.table, key)
    }

    #[tokio::test]
    async fn publishes_and_receives_packets() {
        let bus = MemoryBus::new(16, 1);
        let mut consumer = bus.subscribe::<TestMessage>(TestMessage::topic()).await.unwrap();

        bus.publish(TestMessage {
            value: "hello".to_string(),
        })
        .await
        .unwrap();

        let packet = consumer.recv().await.unwrap().unwrap();
        assert_eq!(packet.data.value, "hello");
        assert_eq!(packet.topic(), TestMessage::topic());
    }

    #[tokio::test]
    async fn custom_consumer_can_map_messages() {
        let bus = MemoryBus::new(16, 1);
        let (tx, rx) = oneshot::channel();
        let shared = Arc::new(Mutex::new(Some(tx)));

        bus.register_consumer::<TestMessage, _>(FnConsumer::new({
            let shared = Arc::clone(&shared);
            move |packet: Packet<TestMessage>| {
                let mut guard = shared.lock().unwrap();
                if let Some(sender) = guard.take() {
                    sender.send(packet.data.value.len()).ok();
                }
                Ok(())
            }
        }))
        .await
        .unwrap();

        bus.publish(TestMessage {
            value: "mapped".to_string(),
        })
        .await
        .unwrap();

        let mapped_len = rx.await.unwrap();
        assert_eq!(mapped_len, 6);
    }

    #[tokio::test]
    async fn bus_enum_can_register_memory_consumers() {
        let bus = Bus::Memory(MemoryBus::new(16, 1));
        let (tx, rx) = oneshot::channel();
        let shared = Arc::new(Mutex::new(Some(tx)));

        let consumer = FnConsumer::new({
            let shared = Arc::clone(&shared);
            move |packet: Packet<TestMessage>| {
                let mut guard = shared.lock().unwrap();
                if let Some(sender) = guard.take() {
                    sender.send(packet.data.value).ok();
                }
                Ok(())
            }
        });

        bus.register_consumer(consumer).await.unwrap();

        bus.publish(TestMessage {
            value: "from-bus".to_string(),
        })
        .await
        .unwrap();

        assert_eq!(rx.await.unwrap(), "from-bus");
    }

    #[tokio::test]
    async fn in_memory_workers_process_messages_concurrently() {
        let bus = MemoryBus::new(16, 2);
        let in_flight = Arc::new(AtomicUsize::new(0));
        let max_in_flight = Arc::new(AtomicUsize::new(0));
        let processed = Arc::new(AtomicUsize::new(0));

        struct SlowConsumer {
            in_flight: Arc<AtomicUsize>,
            max_in_flight: Arc<AtomicUsize>,
            processed: Arc<AtomicUsize>,
        }

        #[async_trait::async_trait]
        impl AsyncConsumer<TestMessage> for SlowConsumer {
            async fn consume(
                &self,
                _packet: Packet<TestMessage>,
            ) -> Result<(), RuntimeError> {
                let current = self.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
                self.max_in_flight.fetch_max(current, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(100)).await;
                self.in_flight.fetch_sub(1, Ordering::SeqCst);
                self.processed.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
        }

        bus.register_async_consumer(SlowConsumer {
            in_flight: in_flight.clone(),
            max_in_flight: max_in_flight.clone(),
            processed: processed.clone(),
        })
        .await
        .unwrap();

        for i in 0..4 {
            bus.publish(TestMessage {
                value: format!("msg-{i}"),
            })
            .await
            .unwrap();
        }

        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        while processed.load(Ordering::SeqCst) < 4 {
            assert!(
                tokio::time::Instant::now() < deadline,
                "timed out waiting for messages to be processed"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }

        assert!(
            max_in_flight.load(Ordering::SeqCst) >= 2,
            "expected at least 2 concurrent workers, got {}",
            max_in_flight.load(Ordering::SeqCst)
        );
    }

    async fn db_test_bus(workers: usize) -> (Arc<DB>, MemoryBus, String) {
        let db = Arc::new(meada_db::connect(&DbConfig::memory()).await.unwrap());
        let case = meada_db::cases::create_case(
            &db,
            meada_core::CreateCaseInput {
                name: "memory-bus-test".to_string(),
                description: None,
                metadata: serde_json::json!({}),
            },
        )
        .await
        .unwrap();
        let case_id = case_id_payload(&case.id);

        let bus = MemoryBus::new(16, workers).with_db(
            db.clone(),
            DbJobConfig {
                poll_interval: Duration::from_millis(10),
                ..Default::default()
            },
        );

        (db, bus, case_id)
    }

    async fn wait_for_status(db: &DB, status: JobStatus, expected: i64) {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);

        loop {
            let count = meada_db::jobs::count_by_status(db, status.clone())
                .await
                .unwrap();

            if count == expected {
                return;
            }

            assert!(
                tokio::time::Instant::now() < deadline,
                "timed out waiting for {expected} jobs with status {status:?}, found {count}"
            );

            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    #[tokio::test]
    async fn db_mode_worker_pool_processes_jobs_concurrently() {
        let (db, bus, case_id) = db_test_bus(2).await;
        let in_flight = Arc::new(AtomicUsize::new(0));
        let max_in_flight = Arc::new(AtomicUsize::new(0));

        struct SlowConsumer {
            in_flight: Arc<AtomicUsize>,
            max_in_flight: Arc<AtomicUsize>,
        }

        #[async_trait::async_trait]
        impl AsyncConsumer<DbTestMessage> for SlowConsumer {
            async fn consume(
                &self,
                _packet: Packet<DbTestMessage>,
            ) -> Result<(), RuntimeError> {
                let current = self.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
                self.max_in_flight.fetch_max(current, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(100)).await;
                self.in_flight.fetch_sub(1, Ordering::SeqCst);
                Ok(())
            }
        }

        bus.register_async_consumer(SlowConsumer {
            in_flight: in_flight.clone(),
            max_in_flight: max_in_flight.clone(),
        })
        .await
        .unwrap();

        for i in 0..4 {
            bus.publish(DbTestMessage {
                case_id: case_id.clone(),
                value: format!("msg-{i}"),
            })
            .await
            .unwrap();
        }

        wait_for_status(&db, JobStatus::Completed, 4).await;
        assert!(
            max_in_flight.load(Ordering::SeqCst) >= 2,
            "expected at least 2 concurrent workers, got {}",
            max_in_flight.load(Ordering::SeqCst)
        );
    }
}
