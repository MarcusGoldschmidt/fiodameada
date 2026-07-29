use crate::message::{AsyncConsumer, Consumer, Message, Packet};
use anyhow::Context;
use meada_core::{EnqueueJobInput, Job, RuntimeError};
use meada_db::DB;
use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::Arc;
use std::time::Duration;
use surrealdb::types::{RecordId, RecordIdKey, ToSql};
use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use tracing::Instrument;
use uuid::Uuid;

const MAX_BACKOFF: Duration = Duration::from_secs(5 * 60);
const BACKOFF_BASE: Duration = Duration::from_secs(1);

#[derive(Debug, Clone)]
pub struct DbJobConfig {
    pub poll_interval: Duration,
    pub lease_duration: Duration,
    pub default_max_attempts: i64,
    pub worker_id: String,
}

impl Default for DbJobConfig {
    fn default() -> Self {
        Self {
            poll_interval: Duration::from_millis(500),
            lease_duration: Duration::from_secs(30),
            default_max_attempts: 3,
            worker_id: Uuid::new_v4().to_string(),
        }
    }
}

#[async_trait::async_trait]
trait JobHandler: Send + Sync {
    async fn process(&self, db: &DB, job: Job);
}

struct SyncJobHandler<T, C> {
    consumer: C,
    _phantom: PhantomData<T>,
}

#[async_trait::async_trait]
impl<T, C> JobHandler for SyncJobHandler<T, C>
where
    T: Message + 'static,
    C: Consumer<T> + 'static,
{
    async fn process(&self, db: &DB, job: Job) {
        process_job::<T, C>(db, &self.consumer, job).await;
    }
}

struct AsyncJobHandler<T, C> {
    consumer: C,
    _phantom: PhantomData<T>,
}

#[async_trait::async_trait]
impl<T, C> JobHandler for AsyncJobHandler<T, C>
where
    T: Message + 'static,
    C: AsyncConsumer<T> + 'static,
{
    async fn process(&self, db: &DB, job: Job) {
        process_job_async::<T, C>(db, &self.consumer, job).await;
    }
}

pub struct DbJobRuntime {
    db: Arc<DB>,
    config: DbJobConfig,
    workers: usize,
    handlers: Arc<Mutex<HashMap<String, Arc<dyn JobHandler>>>>,
    worker_handles: Mutex<Vec<JoinHandle<()>>>,
    recovery: Mutex<Option<JoinHandle<()>>>,
}

impl DbJobRuntime {
    pub fn new(db: Arc<DB>, config: DbJobConfig, workers: usize) -> Self {
        Self {
            db,
            config,
            workers,
            handlers: Arc::new(Mutex::new(HashMap::new())),
            worker_handles: Mutex::new(Vec::new()),
            recovery: Mutex::new(None),
        }
    }

    pub async fn register_consumer<T, C>(&self, consumer: C) -> anyhow::Result<()>
    where
        T: Message + 'static,
        C: Consumer<T> + 'static,
    {
        let topic = T::topic().to_string();

        {
            let mut handlers = self.handlers.lock().await;

            if handlers.contains_key(&topic) {
                anyhow::bail!("a consumer is already registered for topic {topic}");
            }

            handlers.insert(
                topic,
                Arc::new(SyncJobHandler::<T, C> {
                    consumer,
                    _phantom: PhantomData,
                }),
            );
        }

        self.ensure_recovery_task().await;
        self.ensure_worker_pool().await;

        Ok(())
    }

    pub async fn register_async_consumer<T, C>(&self, consumer: C) -> anyhow::Result<()>
    where
        T: Message + 'static,
        C: AsyncConsumer<T> + 'static,
    {
        let topic = T::topic().to_string();

        {
            let mut handlers = self.handlers.lock().await;

            if handlers.contains_key(&topic) {
                anyhow::bail!("a consumer is already registered for topic {topic}");
            }

            handlers.insert(
                topic,
                Arc::new(AsyncJobHandler::<T, C> {
                    consumer,
                    _phantom: PhantomData,
                }),
            );
        }

        self.ensure_recovery_task().await;
        self.ensure_worker_pool().await;

        Ok(())
    }

    #[tracing::instrument(skip(self, msg), fields(job.topic = %T::topic()))]
    pub async fn publish<T: Message>(&self, msg: T) -> anyhow::Result<()> {
        let payload = serde_json::to_value(&msg)
            .with_context(|| format!("failed to serialize message for topic {}", T::topic()))?;

        let case_id = case_id_for_publish(&payload, None)?;

        meada_db::jobs::enqueue_job(
            &self.db,
            EnqueueJobInput {
                case_id,
                topic: T::topic().to_string(),
                kind: T::topic().to_string(),
                payload,
                max_attempts: self.config.default_max_attempts,
            },
        )
        .await?;

        Ok(())
    }

    #[tracing::instrument(skip(self, msgs), fields(batch_size = msgs.len()))]
    pub async fn publish_batch<T: Message>(&self, msgs: Vec<T>) -> anyhow::Result<()> {
        for msg in msgs {
            self.publish(msg).await?;
        }

        Ok(())
    }

    pub fn abort(&self) {
        if let Ok(handles) = self.worker_handles.try_lock() {
            for handle in handles.iter() {
                handle.abort();
            }
        }

        if let Ok(recovery) = self.recovery.try_lock()
            && let Some(handle) = recovery.as_ref()
        {
            handle.abort();
        }
    }

    async fn ensure_worker_pool(&self) {
        let mut handles = self.worker_handles.lock().await;

        if !handles.is_empty() {
            return;
        }

        let worker_count = self.workers.max(1);
        let base_worker_id = self.config.worker_id.clone();
        let poll_interval = self.config.poll_interval;
        let lease = self.config.lease_duration;
        let db = self.db.clone();
        let handlers = self.handlers.clone();

        for index in 0..worker_count {
            let worker_id = format!("{base_worker_id}:{index}");
            let db = db.clone();
            let handlers = handlers.clone();

            handles.push(tokio::spawn(async move {
                worker_loop(db, handlers, worker_id, poll_interval, lease).await;
            }));
        }
    }

    async fn ensure_recovery_task(&self) {
        let mut recovery = self.recovery.lock().await;

        if recovery.is_some() {
            return;
        }

        let db = self.db.clone();
        let interval = self.config.lease_duration.max(Duration::from_secs(1)) / 2;

        *recovery = Some(tokio::spawn(async move {
            loop {
                tokio::time::sleep(interval).await;
                let _ = meada_db::jobs::recover_expired_leases(&db).await;
            }
        }));
    }
}

impl Drop for DbJobRuntime {
    fn drop(&mut self) {
        self.abort();
    }
}

async fn worker_loop(
    db: Arc<DB>,
    handlers: Arc<Mutex<HashMap<String, Arc<dyn JobHandler>>>>,
    worker_id: String,
    poll_interval: Duration,
    lease: Duration,
) {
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

        let topic_refs: Vec<&str> = topics.iter().map(String::as_str).collect();

        match meada_db::jobs::claim_next_job_for_topics(&db, &topic_refs, &worker_id, lease).await
        {
            Ok(Some(job)) => {
                let handler = {
                    let guard = handlers.lock().await;
                    guard.get(&job.topic).cloned()
                };

                if let Some(handler) = handler {
                    handler.process(&db, job).await;
                }
            }
            Ok(None) | Err(_) => {
                tokio::time::sleep(poll_interval).await;
            }
        }
    }
}

async fn process_job_async<T, C>(db: &DB, consumer: &C, job: Job)
where
    T: Message,
    C: AsyncConsumer<T>,
{
    let span = tracing::info_span!(
        "process_job_async",
        job.id = ?job.id,
        job.topic = %job.topic,
        job.attempts = job.attempts,
    );
    async {
        let packet = match job_to_packet::<T>(&job) {
            Ok(packet) => packet,
            Err(error) => {
                tracing::error!(
                    job_id = ?job.id,
                    topic = %job.topic,
                    error = %error,
                    "failed to deserialize job payload"
                );
                let _ = meada_db::jobs::fail_job(db, &job.id, &format!("{error:#}"), None).await;
                return;
            }
        };

        match consumer.consume(packet).await {
            result => handle_consumer_result(db, &job, result).await,
        }
    }
    .instrument(span)
    .await;
}

async fn process_job<T, C>(db: &DB, consumer: &C, job: Job)
where
    T: Message,
    C: Consumer<T>,
{
    let span = tracing::info_span!(
        "process_job",
        job.id = ?job.id,
        job.topic = %job.topic,
        job.attempts = job.attempts,
    );
    async {
        let packet = match job_to_packet::<T>(&job) {
            Ok(packet) => packet,
            Err(error) => {
                tracing::error!(
                    job_id = ?job.id,
                    topic = %job.topic,
                    error = %error,
                    "failed to deserialize job payload"
                );
                let _ = meada_db::jobs::fail_job(db, &job.id, &format!("{error:#}"), None).await;
                return;
            }
        };

        match consumer.consume(packet) {
            result => handle_consumer_result(db, &job, result).await,
        }
    }
    .instrument(span)
    .await;
}

#[tracing::instrument(
    skip(db, job),
    fields(
        job.id = ?job.id,
        job.topic = %job.topic,
        job.attempts = job.attempts,
    )
)]
async fn handle_consumer_result(db: &DB, job: &Job, result: Result<(), RuntimeError>) {
    match result {
        Ok(()) => {
            let _ = meada_db::jobs::complete_job(db, &job.id).await;
        }
        Err(RuntimeError::Skipped(reason)) => {
            tracing::debug!(
                job_id = ?job.id,
                topic = %job.topic,
                reason = %reason,
                "job skipped"
            );
            let _ = meada_db::jobs::skip_job(db, &job.id, &reason.to_string()).await;
        }
        Err(RuntimeError::Retryable(reason)) => {
            let retry_after = RuntimeError::Retryable(reason.clone()).retry_after();
            let backoff = retry_backoff(job.attempts, retry_after);
            let message = format!("retryable: {reason}");
            tracing::warn!(
                job_id = ?job.id,
                topic = %job.topic,
                attempts = job.attempts,
                backoff_ms = backoff.as_millis() as u64,
                reason = %reason,
                "job scheduled for retry"
            );
            let _ = meada_db::jobs::fail_job(db, &job.id, &message, Some(backoff)).await;
        }
        Err(RuntimeError::Fatal(reason)) => {
            let message = format!("fatal: {reason}");
            tracing::error!(
                job_id = ?job.id,
                topic = %job.topic,
                reason = %reason,
                "job marked dead"
            );
            let _ = meada_db::jobs::dead_job(db, &job.id, &message).await;
        }
        Err(RuntimeError::Other { message }) => {
            let backoff = backoff_for_attempt(job.attempts);
            tracing::warn!(
                job_id = ?job.id,
                topic = %job.topic,
                attempts = job.attempts,
                backoff_ms = backoff.as_millis() as u64,
                message = %message,
                "job failed with retryable error"
            );
            let _ = meada_db::jobs::fail_job(db, &job.id, &message, Some(backoff)).await;
        }
    }
}

fn record_id_payload(id: &RecordId) -> String {
    let key = match &id.key {
        RecordIdKey::String(s) => s.clone(),
        RecordIdKey::Uuid(u) => u.to_string(),
        RecordIdKey::Number(n) => n.to_string(),
        _ => return id.to_sql(),
    };
    format!("{}:{}", id.table, key)
}

fn job_to_packet<T: Message>(job: &Job) -> anyhow::Result<Packet<T>> {
    let data = serde_json::from_value::<T>(job.payload.clone())
        .with_context(|| format!("failed to deserialize job payload for topic {}", job.topic))?;

    Ok(Packet {
        id: record_id_payload(&job.id),
        created_at: job.created_at,
        data,
        headers: HashMap::new(),
    })
}

fn backoff_for_attempt(attempts: i64) -> Duration {
    let exponent = attempts.clamp(0, 32) as u32;
    let backoff = BACKOFF_BASE.saturating_mul(2u32.saturating_pow(exponent));

    backoff.min(MAX_BACKOFF)
}

fn retry_backoff(attempts: i64, retry_after: Option<Duration>) -> Duration {
    let default = backoff_for_attempt(attempts);

    match retry_after {
        Some(duration) => duration.max(default),
        None => default,
    }
}

pub fn case_id_for_publish(
    payload: &serde_json::Value,
    fallback: Option<RecordId>,
) -> anyhow::Result<RecordId> {
    if let Some(id) = payload.get("case_id").and_then(|v| v.as_str()) {
        return RecordId::parse_simple(id)
            .with_context(|| format!("invalid case_id in message payload: {id}"));
    }

    fallback.context("case_id must be present in message payload")
}

#[cfg(test)]
mod tests {
    use super::*;
    use surrealdb::types::ToSql;

    #[test]
    fn record_id_payload_round_trips_uuid_job_id() {
        let id = RecordId::new("job", "4547627d-b50e-4ecd-80b2-474489e76ede");
        let payload = record_id_payload(&id);
        assert_eq!(payload, "job:4547627d-b50e-4ecd-80b2-474489e76ede");
        assert!(!payload.contains('`'));

        let parsed = RecordId::parse_simple(&payload).unwrap();
        assert_eq!(parsed, id);
    }

    #[test]
    fn record_id_payload_differs_from_to_sql_for_uuid_job_id() {
        let id = RecordId::new("job", "4547627d-b50e-4ecd-80b2-474489e76ede");
        assert_ne!(record_id_payload(&id), id.to_sql());
        assert!(id.to_sql().contains('`'));
    }
}
