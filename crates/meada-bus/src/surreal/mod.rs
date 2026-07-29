use crate::bus::MessageBus;
use crate::db_workers::{DbJobConfig, DbJobRuntime};
use crate::message::{AsyncConsumer, Consumer, Message};
use meada_db::DB;
use std::sync::Arc;
use std::time::Duration;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct SurrealBusConfig {
    pub poll_interval: Duration,
    pub lease_duration: Duration,
    pub default_max_attempts: i64,
    pub worker_id: String,
}

impl Default for SurrealBusConfig {
    fn default() -> Self {
        Self {
            poll_interval: Duration::from_millis(500),
            lease_duration: Duration::from_secs(30),
            default_max_attempts: 3,
            worker_id: Uuid::new_v4().to_string(),
        }
    }
}

impl From<SurrealBusConfig> for DbJobConfig {
    fn from(config: SurrealBusConfig) -> Self {
        Self {
            poll_interval: config.poll_interval,
            lease_duration: config.lease_duration,
            default_max_attempts: config.default_max_attempts,
            worker_id: config.worker_id,
        }
    }
}

pub struct SurrealBus {
    runtime: DbJobRuntime,
    config: SurrealBusConfig,
}

impl SurrealBus {
    pub fn new(db: Arc<DB>, config: SurrealBusConfig, workers: usize) -> Self {
        let db_config: DbJobConfig = config.clone().into();

        Self {
            runtime: DbJobRuntime::new(db, db_config, workers),
            config,
        }
    }

    pub fn config(&self) -> &SurrealBusConfig {
        &self.config
    }

    pub async fn register_consumer<T, C>(&self, consumer: C) -> anyhow::Result<()>
    where
        T: Message + 'static,
        C: Consumer<T> + 'static,
    {
        self.runtime.register_consumer(consumer).await
    }

    pub async fn register_async_consumer<T, C>(&self, consumer: C) -> anyhow::Result<()>
    where
        T: Message + 'static,
        C: AsyncConsumer<T> + 'static,
    {
        self.runtime.register_async_consumer(consumer).await
    }
}

#[async_trait::async_trait]
impl MessageBus for SurrealBus {
    async fn publish<T: Message>(&self, msg: T) -> anyhow::Result<()> {
        self.runtime.publish(msg).await
    }

    async fn publish_batch<T: Message>(&self, msgs: Vec<T>) -> anyhow::Result<()> {
        self.runtime.publish_batch(msgs).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::{FnConsumer, Packet};
    use meada_core::{JobStatus, RuntimeError, SkipReason};
    use meada_db::DbConfig;
    use serde::{Deserialize, Serialize};
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
    struct TestMessage {
        case_id: String,
        value: String,
    }

    impl Message for TestMessage {
        fn topic() -> &'static str {
            "surreal.test"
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

    async fn test_bus(default_max_attempts: i64, workers: usize) -> (Arc<DB>, SurrealBus, String) {
        let db = Arc::new(meada_db::connect(&DbConfig::memory()).await.unwrap());
        let case = meada_db::cases::create_case(
            &db,
            meada_core::CreateCaseInput {
                name: "bus-test".to_string(),
                description: None,
                metadata: serde_json::json!({}),
            },
        )
        .await
        .unwrap();
        let case_id = case_id_payload(&case.id);

        let bus = SurrealBus::new(
            db.clone(),
            SurrealBusConfig {
                poll_interval: Duration::from_millis(10),
                default_max_attempts,
                ..Default::default()
            },
            workers,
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
    async fn publish_and_consume_completes_job() {
        let (db, bus, case_id) = test_bus(3, 1).await;
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

        bus.register_consumer::<TestMessage, _>(FnConsumer::new(
            move |packet: Packet<TestMessage>| {
                tx.send(packet.data.value).unwrap();
                Ok(())
            },
        ))
        .await
        .unwrap();

        bus.publish(TestMessage {
            case_id: case_id.clone(),
            value: "hello".to_string(),
        })
        .await
        .unwrap();

        let received = tokio::time::timeout(Duration::from_secs(10), rx.recv())
            .await
            .unwrap()
            .unwrap();

        assert_eq!(received, "hello");
        wait_for_status(&db, JobStatus::Completed, 1).await;
    }

    #[tokio::test]
    async fn job_packet_id_matches_claimed_job_record_id() {
        let (db, bus, case_id) = test_bus(3, 1).await;
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

        bus.register_consumer::<TestMessage, _>(FnConsumer::new(
            move |packet: Packet<TestMessage>| {
                tx.send(packet.id).unwrap();
                Ok(())
            },
        ))
        .await
        .unwrap();

        bus.publish(TestMessage {
            case_id: case_id.clone(),
            value: "job-id-check".to_string(),
        })
        .await
        .unwrap();

        let packet_id = tokio::time::timeout(Duration::from_secs(10), rx.recv())
            .await
            .unwrap()
            .unwrap();

        assert!(!packet_id.contains('`'));

        let parsed = surrealdb::types::RecordId::parse_simple(&packet_id).unwrap();
        let case_record_id = surrealdb::types::RecordId::parse_simple(&case_id).unwrap();
        let jobs = meada_db::jobs::list_jobs_by_case(
            &db,
            meada_db::jobs::ListJobsFilter {
                case_id: &case_record_id,
                topic: Some(TestMessage::topic()),
                status: None,
                limit: None,
            },
        )
        .await
        .unwrap();

        assert_eq!(jobs.len(), 1);
        assert_eq!(parsed, jobs[0].id);
        wait_for_status(&db, JobStatus::Completed, 1).await;
    }

    #[tokio::test]
    async fn failing_consumer_sends_job_to_dead_after_max_attempts() {
        let (db, bus, case_id) = test_bus(1, 1).await;

        bus.register_consumer::<TestMessage, _>(FnConsumer::new(|_packet: Packet<TestMessage>| {
            Err(RuntimeError::Other {
                message: "always fails".to_string(),
            })
        }))
        .await
        .unwrap();

        bus.publish(TestMessage {
            case_id: case_id.clone(),
            value: "doomed".to_string(),
        })
        .await
        .unwrap();

        wait_for_status(&db, JobStatus::Dead, 1).await;

        assert_eq!(
            meada_db::jobs::count_by_status(&db, JobStatus::Completed)
                .await
                .unwrap(),
            0
        );
    }

    #[tokio::test]
    async fn transient_failure_retries_until_success() {
        let (db, bus, case_id) = test_bus(3, 1).await;
        let attempts = Arc::new(AtomicUsize::new(0));

        bus.register_consumer::<TestMessage, _>(FnConsumer::new({
            let attempts = attempts.clone();
            move |_packet: Packet<TestMessage>| {
                if attempts.fetch_add(1, Ordering::SeqCst) == 0 {
                    return Err(RuntimeError::Other {
                        message: "transient failure".to_string(),
                    });
                }

                Ok(())
            }
        }))
        .await
        .unwrap();

        bus.publish(TestMessage {
            case_id: case_id.clone(),
            value: "flaky".to_string(),
        })
        .await
        .unwrap();

        wait_for_status(&db, JobStatus::Completed, 1).await;
        assert_eq!(attempts.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn duplicate_consumer_registration_is_rejected() {
        let (_db, bus, _case_id) = test_bus(3, 1).await;

        bus.register_consumer::<TestMessage, _>(FnConsumer::new(|_packet: Packet<TestMessage>| {
            Ok(())
        }))
        .await
        .unwrap();

        let duplicate = bus
            .register_consumer::<TestMessage, _>(FnConsumer::new(|_packet: Packet<TestMessage>| {
                Ok(())
            }))
            .await;

        assert!(duplicate.is_err());
    }

    #[tokio::test]
    async fn publish_batch_processes_all_messages() {
        let (db, bus, case_id) = test_bus(3, 1).await;
        let processed = Arc::new(AtomicUsize::new(0));

        bus.register_consumer::<TestMessage, _>(FnConsumer::new({
            let processed = processed.clone();
            move |_packet: Packet<TestMessage>| {
                processed.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
        }))
        .await
        .unwrap();

        let batch = (0..5)
            .map(|i| TestMessage {
                case_id: case_id.clone(),
                value: format!("msg-{i}"),
            })
            .collect();

        bus.publish_batch(batch).await.unwrap();

        wait_for_status(&db, JobStatus::Completed, 5).await;
        assert_eq!(processed.load(Ordering::SeqCst), 5);
    }

    #[tokio::test]
    async fn skipped_consumer_marks_job_as_skipped() {
        let (db, bus, case_id) = test_bus(3, 1).await;

        bus.register_consumer::<TestMessage, _>(FnConsumer::new(|_packet: Packet<TestMessage>| {
            Err(RuntimeError::Skipped(SkipReason::EmptyPage))
        }))
        .await
        .unwrap();

        bus.publish(TestMessage {
            case_id: case_id.clone(),
            value: "skip-me".to_string(),
        })
        .await
        .unwrap();

        wait_for_status(&db, JobStatus::Skipped, 1).await;
    }

    #[tokio::test]
    async fn fatal_consumer_marks_job_as_dead_immediately() {
        use meada_core::FatalReason;

        let (db, bus, case_id) = test_bus(3, 1).await;

        bus.register_consumer::<TestMessage, _>(FnConsumer::new(|_packet: Packet<TestMessage>| {
            Err(RuntimeError::Fatal(FatalReason::NotFound {
                resource: "missing".to_string(),
            }))
        }))
        .await
        .unwrap();

        bus.publish(TestMessage {
            case_id: case_id.clone(),
            value: "fatal".to_string(),
        })
        .await
        .unwrap();

        wait_for_status(&db, JobStatus::Dead, 1).await;

        assert_eq!(
            meada_db::jobs::count_by_status(&db, JobStatus::Completed)
                .await
                .unwrap(),
            0
        );
    }

    #[tokio::test]
    async fn global_worker_pool_processes_jobs_concurrently() {
        let (db, bus, case_id) = test_bus(3, 2).await;
        let in_flight = Arc::new(AtomicUsize::new(0));
        let max_in_flight = Arc::new(AtomicUsize::new(0));

        struct SlowConsumer {
            in_flight: Arc<AtomicUsize>,
            max_in_flight: Arc<AtomicUsize>,
        }

        #[async_trait::async_trait]
        impl AsyncConsumer<TestMessage> for SlowConsumer {
            async fn consume(
                &self,
                _packet: Packet<TestMessage>,
            ) -> Result<(), meada_core::RuntimeError> {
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
            bus.publish(TestMessage {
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

    #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
    struct OtherTestMessage {
        case_id: String,
        value: String,
    }

    impl Message for OtherTestMessage {
        fn topic() -> &'static str {
            "surreal.other"
        }
    }

    #[tokio::test]
    async fn cross_topic_claim_processes_multiple_registered_topics() {
        let (db, bus, case_id) = test_bus(3, 1).await;
        let test_processed = Arc::new(AtomicUsize::new(0));
        let other_processed = Arc::new(AtomicUsize::new(0));

        bus.register_consumer::<TestMessage, _>(FnConsumer::new({
            let test_processed = test_processed.clone();
            move |_packet: Packet<TestMessage>| {
                test_processed.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
        }))
        .await
        .unwrap();

        bus.register_consumer::<OtherTestMessage, _>(FnConsumer::new({
            let other_processed = other_processed.clone();
            move |_packet: Packet<OtherTestMessage>| {
                other_processed.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
        }))
        .await
        .unwrap();

        bus.publish(TestMessage {
            case_id: case_id.clone(),
            value: "from-test".to_string(),
        })
        .await
        .unwrap();

        bus.publish(OtherTestMessage {
            case_id: case_id.clone(),
            value: "from-other".to_string(),
        })
        .await
        .unwrap();

        wait_for_status(&db, JobStatus::Completed, 2).await;
        assert_eq!(test_processed.load(Ordering::SeqCst), 1);
        assert_eq!(other_processed.load(Ordering::SeqCst), 1);
    }
}
