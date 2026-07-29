use meada_core::{CreateCaseInput, EnqueueJobInput, JobEventKind, JobStatus};
use meada_db::{cases, DB, DbConfig, connect, job_events, jobs};
use std::time::Duration;
use surrealdb::types::RecordId;

async fn test_db() -> DB {
    connect(&DbConfig::memory()).await.unwrap()
}

async fn create_test_case(db: &DB) -> RecordId {
    cases::create_case(
        db,
        CreateCaseInput {
            name: "Test Case".to_string(),
            description: None,
            metadata: serde_json::json!({}),
        },
    )
    .await
    .unwrap()
    .id
}

async fn input(db: &DB, topic: &str) -> EnqueueJobInput {
    EnqueueJobInput {
        case_id: create_test_case(db).await,
        topic: topic.to_string(),
        kind: topic.to_string(),
        payload: serde_json::json!({ "url": "https://example.com" }),
        max_attempts: 2,
    }
}

#[tokio::test]
async fn filesystem_engine_persists_jobs() {
    let root = std::env::temp_dir().join(format!("meada-db-test-{}", uuid::Uuid::new_v4()));

    {
        let db = connect(&DbConfig::filesystem(&root)).await.unwrap();
        let case_id = create_test_case(&db).await;
        jobs::enqueue_job(
            &db,
            EnqueueJobInput {
                case_id,
                topic: "persisted.topic".to_string(),
                kind: "persisted.topic".to_string(),
                payload: serde_json::json!({ "url": "https://example.com" }),
                max_attempts: 2,
            },
        )
        .await
        .unwrap();
    }

    // Reabre o banco do disco e confere que o job sobreviveu. O lock do
    // SurrealKV pode demorar alguns instantes para ser liberado após o drop.
    let db = {
        let mut attempts = 0;
        loop {
            match connect(&DbConfig::filesystem(&root)).await {
                Ok(db) => break db,
                Err(error) if attempts < 50 => {
                    attempts += 1;
                    let _ = error;
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                Err(error) => panic!("failed to reopen database: {error:#}"),
            }
        }
    };
    let queued = jobs::count_by_status(&db, JobStatus::Queued).await.unwrap();
    assert_eq!(queued, 1);

    drop(db);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn schema_sync_is_idempotent() {
    let db = test_db().await;

    // Rodar o sync de novo sobre o mesmo banco não pode falhar nem duplicar nada.
    meada_db::embedded_schema::sync(&db).await.unwrap();

    let job = jobs::enqueue_job(&db, input(&db, "sync.check").await)
        .await
        .unwrap();
    assert_eq!(job.status, JobStatus::Queued);
}

#[tokio::test]
async fn enqueue_claim_complete_lifecycle() {
    let db = test_db().await;
    let case_id = create_test_case(&db).await;

    let job = jobs::enqueue_job(
        &db,
        EnqueueJobInput {
            case_id: case_id.clone(),
            topic: "fetch.evidence".to_string(),
            kind: "fetch.evidence".to_string(),
            payload: serde_json::json!({ "url": "https://example.com" }),
            max_attempts: 2,
        },
    )
    .await
    .unwrap();
    assert_eq!(job.status, JobStatus::Queued);
    assert_eq!(job.attempts, 0);
    assert_eq!(jobs::count_by_status(&db, JobStatus::Queued).await.unwrap(), 1);

    let claimed = jobs::claim_next_job(&db, "fetch.evidence", "worker-1", Duration::from_secs(30))
        .await
        .unwrap()
        .expect("job should be claimable");

    assert_eq!(claimed.id, job.id);
    assert_eq!(claimed.status, JobStatus::Running);
    assert_eq!(claimed.attempts, 1);
    assert_eq!(claimed.worker_id.as_deref(), Some("worker-1"));
    assert!(claimed.leased_until.is_some());
    assert!(claimed.started_at.is_some());

    // Sem jobs disponíveis enquanto o lease está ativo.
    let second = jobs::claim_next_job(&db, "fetch.evidence", "worker-2", Duration::from_secs(30))
        .await
        .unwrap();
    assert!(second.is_none());

    jobs::complete_job(&db, &job.id).await.unwrap();

    let final_job = jobs::get_job(&db, &job.id).await.unwrap().unwrap();
    assert_eq!(final_job.status, JobStatus::Completed);
    assert!(final_job.duration_ms.is_some());

    let events = job_events::list_job_events(&db, &job.id).await.unwrap();
    let kinds: Vec<_> = events.iter().map(|e| e.event.clone()).collect();
    assert_eq!(
        kinds,
        vec![
            JobEventKind::Queued,
            JobEventKind::Claimed,
            JobEventKind::Completed
        ]
    );
}

#[tokio::test]
async fn claim_ignores_other_topics() {
    let db = test_db().await;

    jobs::enqueue_job(&db, input(&db, "topic.a").await).await.unwrap();

    let claimed = jobs::claim_next_job(&db, "topic.b", "worker-1", Duration::from_secs(30))
        .await
        .unwrap();

    assert!(claimed.is_none());
}

#[tokio::test]
async fn claim_for_topics_picks_oldest_globally() {
    let db = test_db().await;
    let case_id = create_test_case(&db).await;

    let older = jobs::enqueue_job(
        &db,
        EnqueueJobInput {
            case_id: case_id.clone(),
            topic: "topic.a".to_string(),
            kind: "topic.a".to_string(),
            payload: serde_json::json!({ "order": 1 }),
            max_attempts: 2,
        },
    )
    .await
    .unwrap();

    tokio::time::sleep(Duration::from_millis(10)).await;

    jobs::enqueue_job(
        &db,
        EnqueueJobInput {
            case_id: case_id.clone(),
            topic: "topic.b".to_string(),
            kind: "topic.b".to_string(),
            payload: serde_json::json!({ "order": 2 }),
            max_attempts: 2,
        },
    )
    .await
    .unwrap();

    let claimed = jobs::claim_next_job_for_topics(
        &db,
        &["topic.a", "topic.b"],
        "worker-1",
        Duration::from_secs(30),
    )
    .await
    .unwrap()
    .expect("should claim oldest job across topics");

    assert_eq!(claimed.id, older.id);
    assert_eq!(claimed.topic, "topic.a");
}

#[tokio::test]
async fn claim_for_topics_respects_filter() {
    let db = test_db().await;

    jobs::enqueue_job(&db, input(&db, "topic.c").await).await.unwrap();

    let claimed = jobs::claim_next_job_for_topics(
        &db,
        &["topic.a", "topic.b"],
        "worker-1",
        Duration::from_secs(30),
    )
    .await
    .unwrap();

    assert!(claimed.is_none());
}

#[tokio::test]
async fn claim_for_topics_empty_returns_none() {
    let db = test_db().await;

    jobs::enqueue_job(&db, input(&db, "topic.a").await).await.unwrap();

    let claimed = jobs::claim_next_job_for_topics(&db, &[], "worker-1", Duration::from_secs(30))
        .await
        .unwrap();

    assert!(claimed.is_none());
}

#[tokio::test]
async fn concurrent_claim_for_topics_no_double_handout() {
    let db = test_db().await;
    let case_id = create_test_case(&db).await;

    jobs::enqueue_job(
        &db,
        EnqueueJobInput {
            case_id: case_id.clone(),
            topic: "topic.a".to_string(),
            kind: "topic.a".to_string(),
            payload: serde_json::json!({ "url": "https://example.com" }),
            max_attempts: 2,
        },
    )
    .await
    .unwrap();

    let (a, b) = tokio::join!(
        jobs::claim_next_job_for_topics(
            &db,
            &["topic.a", "topic.b"],
            "worker-a",
            Duration::from_secs(30),
        ),
        jobs::claim_next_job_for_topics(
            &db,
            &["topic.a", "topic.b"],
            "worker-b",
            Duration::from_secs(30),
        ),
    );

    let winners = [a, b]
        .into_iter()
        .filter_map(|result| result.ok().flatten())
        .count();

    assert!(winners <= 1, "job was claimed by more than one worker");
}

#[tokio::test]
async fn failed_job_retries_then_dies() {
    let db = test_db().await;
    let case_id = create_test_case(&db).await;

    let job = jobs::enqueue_job(
        &db,
        EnqueueJobInput {
            case_id: case_id.clone(),
            topic: "flaky.topic".to_string(),
            kind: "flaky.topic".to_string(),
            payload: serde_json::json!({ "url": "https://example.com" }),
            max_attempts: 2,
        },
    )
    .await
    .unwrap();

    // Primeira tentativa: falha com retry imediato.
    jobs::claim_next_job(&db, "flaky.topic", "worker-1", Duration::from_secs(30))
        .await
        .unwrap()
        .expect("first claim");

    let status = jobs::fail_job(&db, &job.id, "boom", Some(Duration::ZERO))
        .await
        .unwrap();
    assert_eq!(status, JobStatus::Retrying);

    // Segunda tentativa: atinge max_attempts (2) e morre.
    jobs::claim_next_job(&db, "flaky.topic", "worker-1", Duration::from_secs(30))
        .await
        .unwrap()
        .expect("second claim");

    let status = jobs::fail_job(&db, &job.id, "boom again", Some(Duration::ZERO))
        .await
        .unwrap();
    assert_eq!(status, JobStatus::Dead);

    let final_job = jobs::get_job(&db, &job.id).await.unwrap().unwrap();
    assert_eq!(final_job.status, JobStatus::Dead);
    assert_eq!(final_job.last_error.as_deref(), Some("boom again"));
    assert!(final_job.duration_ms.is_some());

    let events = job_events::list_job_events(&db, &job.id).await.unwrap();
    let kinds: Vec<_> = events.iter().map(|e| e.event.clone()).collect();
    assert_eq!(
        kinds,
        vec![
            JobEventKind::Queued,
            JobEventKind::Claimed,
            JobEventKind::RetryScheduled,
            JobEventKind::Claimed,
            JobEventKind::Dead
        ]
    );
}

#[tokio::test]
async fn retry_backoff_delays_availability() {
    let db = test_db().await;
    let case_id = create_test_case(&db).await;

    let job = jobs::enqueue_job(
        &db,
        EnqueueJobInput {
            case_id: case_id.clone(),
            topic: "slow.retry".to_string(),
            kind: "slow.retry".to_string(),
            payload: serde_json::json!({ "url": "https://example.com" }),
            max_attempts: 2,
        },
    )
    .await
    .unwrap();

    jobs::claim_next_job(&db, "slow.retry", "worker-1", Duration::from_secs(30))
        .await
        .unwrap()
        .expect("claim");

    jobs::fail_job(&db, &job.id, "later", Some(Duration::from_secs(60)))
        .await
        .unwrap();

    // available_at está no futuro, então nada para pegar agora.
    let claimed = jobs::claim_next_job(&db, "slow.retry", "worker-1", Duration::from_secs(30))
        .await
        .unwrap();
    assert!(claimed.is_none());
}

#[tokio::test]
async fn recover_expired_leases_requeues_stuck_jobs() {
    let db = test_db().await;
    let case_id = create_test_case(&db).await;

    let job = jobs::enqueue_job(
        &db,
        EnqueueJobInput {
            case_id: case_id.clone(),
            topic: "stuck.topic".to_string(),
            kind: "stuck.topic".to_string(),
            payload: serde_json::json!({ "url": "https://example.com" }),
            max_attempts: 2,
        },
    )
    .await
    .unwrap();

    jobs::claim_next_job(&db, "stuck.topic", "worker-1", Duration::from_millis(10))
        .await
        .unwrap()
        .expect("claim");

    tokio::time::sleep(Duration::from_millis(50)).await;

    let recovered = jobs::recover_expired_leases(&db).await.unwrap();
    assert_eq!(recovered, 1);

    let requeued = jobs::get_job(&db, &job.id).await.unwrap().unwrap();
    assert_eq!(requeued.status, JobStatus::Retrying);
    assert!(requeued.worker_id.is_none());

    // O job volta a ficar disponível para claim.
    let reclaimed = jobs::claim_next_job(&db, "stuck.topic", "worker-2", Duration::from_secs(30))
        .await
        .unwrap()
        .expect("reclaim after lease expiry");
    assert_eq!(reclaimed.attempts, 2);
}

#[tokio::test]
async fn concurrent_claims_never_hand_out_the_same_job_twice() {
    let db = test_db().await;
    let case_id = create_test_case(&db).await;

    jobs::enqueue_job(
        &db,
        EnqueueJobInput {
            case_id: case_id.clone(),
            topic: "contended.topic".to_string(),
            kind: "contended.topic".to_string(),
            payload: serde_json::json!({ "url": "https://example.com" }),
            max_attempts: 2,
        },
    )
    .await
    .unwrap();

    let (a, b) = tokio::join!(
        jobs::claim_next_job(&db, "contended.topic", "worker-a", Duration::from_secs(30)),
        jobs::claim_next_job(&db, "contended.topic", "worker-b", Duration::from_secs(30)),
    );

    // Conflitos de escrita podem virar erro; o que não pode acontecer é os
    // dois workers receberem o mesmo job.
    let winners = [a, b]
        .into_iter()
        .filter_map(|result| result.ok().flatten())
        .count();

    assert!(winners <= 1, "job was claimed by more than one worker");
}

#[tokio::test]
async fn skip_job_marks_job_as_skipped() {
    let db = test_db().await;
    let case_id = create_test_case(&db).await;

    let job = jobs::enqueue_job(
        &db,
        EnqueueJobInput {
            case_id: case_id.clone(),
            topic: "skip.topic".to_string(),
            kind: "skip.topic".to_string(),
            payload: serde_json::json!({ "url": "https://example.com" }),
            max_attempts: 2,
        },
    )
    .await
    .unwrap();

    jobs::claim_next_job(&db, "skip.topic", "worker-1", Duration::from_secs(30))
        .await
        .unwrap()
        .expect("claim");

    jobs::skip_job(&db, &job.id, "skipped: empty page")
        .await
        .unwrap();

    let final_job = jobs::get_job(&db, &job.id).await.unwrap().unwrap();
    assert_eq!(final_job.status, JobStatus::Skipped);
    assert_eq!(
        final_job.last_error.as_deref(),
        Some("skipped: empty page")
    );
    assert!(final_job.duration_ms.is_some());

    let events = job_events::list_job_events(&db, &job.id).await.unwrap();
    let kinds: Vec<_> = events.iter().map(|e| e.event.clone()).collect();
    assert_eq!(
        kinds,
        vec![
            JobEventKind::Queued,
            JobEventKind::Claimed,
            JobEventKind::Skipped
        ]
    );
}

#[tokio::test]
async fn dead_job_marks_job_as_dead_immediately() {
    let db = test_db().await;
    let case_id = create_test_case(&db).await;

    let job = jobs::enqueue_job(
        &db,
        EnqueueJobInput {
            case_id: case_id.clone(),
            topic: "fatal.topic".to_string(),
            kind: "fatal.topic".to_string(),
            payload: serde_json::json!({ "url": "https://example.com" }),
            max_attempts: 5,
        },
    )
    .await
    .unwrap();

    jobs::claim_next_job(&db, "fatal.topic", "worker-1", Duration::from_secs(30))
        .await
        .unwrap()
        .expect("claim");

    jobs::dead_job(&db, &job.id, "fatal: not found: missing")
        .await
        .unwrap();

    let final_job = jobs::get_job(&db, &job.id).await.unwrap().unwrap();
    assert_eq!(final_job.status, JobStatus::Dead);
    assert_eq!(final_job.attempts, 1);
    assert_eq!(
        final_job.last_error.as_deref(),
        Some("fatal: not found: missing")
    );
    assert!(final_job.duration_ms.is_some());

    let events = job_events::list_job_events(&db, &job.id).await.unwrap();
    let kinds: Vec<_> = events.iter().map(|e| e.event.clone()).collect();
    assert_eq!(
        kinds,
        vec![
            JobEventKind::Queued,
            JobEventKind::Claimed,
            JobEventKind::Dead
        ]
    );
}

#[tokio::test]
async fn list_jobs_by_case_filters() {
    let db = test_db().await;
    let case_a = create_test_case(&db).await;
    let case_b = create_test_case(&db).await;

    jobs::enqueue_job(
        &db,
        EnqueueJobInput {
            case_id: case_a.clone(),
            topic: "run_extractor".to_string(),
            kind: "run_extractor".to_string(),
            payload: serde_json::json!({}),
            max_attempts: 1,
        },
    )
    .await
    .unwrap();

    let completed = jobs::enqueue_job(
        &db,
        EnqueueJobInput {
            case_id: case_a.clone(),
            topic: "dispatch_evidence".to_string(),
            kind: "dispatch_evidence".to_string(),
            payload: serde_json::json!({}),
            max_attempts: 1,
        },
    )
    .await
    .unwrap();
    jobs::complete_job(&db, &completed.id).await.unwrap();

    jobs::enqueue_job(
        &db,
        EnqueueJobInput {
            case_id: case_b.clone(),
            topic: "run_extractor".to_string(),
            kind: "run_extractor".to_string(),
            payload: serde_json::json!({}),
            max_attempts: 1,
        },
    )
    .await
    .unwrap();

    let all = jobs::list_jobs_by_case(
        &db,
        jobs::ListJobsFilter {
            case_id: &case_a,
            topic: None,
            status: None,
            limit: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(all.len(), 2);

    let by_topic = jobs::list_jobs_by_case(
        &db,
        jobs::ListJobsFilter {
            case_id: &case_a,
            topic: Some("run_extractor"),
            status: None,
            limit: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(by_topic.len(), 1);
    assert_eq!(by_topic[0].topic, "run_extractor");

    let by_status = jobs::list_jobs_by_case(
        &db,
        jobs::ListJobsFilter {
            case_id: &case_a,
            topic: None,
            status: Some(JobStatus::Completed),
            limit: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(by_status.len(), 1);
    assert_eq!(by_status[0].id, completed.id);
}

#[tokio::test]
async fn duration_ms_set_on_terminal_states() {
    let db = test_db().await;
    let case_id = create_test_case(&db).await;

    let job = jobs::enqueue_job(
        &db,
        EnqueueJobInput {
            case_id: case_id.clone(),
            topic: "duration.topic".to_string(),
            kind: "duration.topic".to_string(),
            payload: serde_json::json!({}),
            max_attempts: 1,
        },
    )
    .await
    .unwrap();

    assert!(job.started_at.is_none());
    assert!(job.duration_ms.is_none());

    jobs::claim_next_job(&db, "duration.topic", "worker-1", Duration::from_secs(30))
        .await
        .unwrap()
        .expect("claim");

    tokio::time::sleep(Duration::from_millis(50)).await;

    jobs::complete_job(&db, &job.id).await.unwrap();

    let final_job = jobs::get_job(&db, &job.id).await.unwrap().unwrap();
    assert_eq!(final_job.status, JobStatus::Completed);
    assert!(final_job.duration_ms.is_some());
    assert!(
        final_job.duration_ms.unwrap() >= 50,
        "expected duration >= 50ms, got {:?}",
        final_job.duration_ms
    );
}

#[tokio::test]
async fn reprocess_dead_job_requeues_with_reset_attempts() {
    let db = test_db().await;
    let case_id = create_test_case(&db).await;

    let job = jobs::enqueue_job(
        &db,
        EnqueueJobInput {
            case_id: case_id.clone(),
            topic: "reprocess.topic".to_string(),
            kind: "reprocess.topic".to_string(),
            payload: serde_json::json!({ "url": "https://example.com" }),
            max_attempts: 5,
        },
    )
    .await
    .unwrap();

    jobs::claim_next_job(&db, "reprocess.topic", "worker-1", Duration::from_secs(30))
        .await
        .unwrap()
        .expect("claim");

    jobs::dead_job(&db, &job.id, "fatal: not found: missing")
        .await
        .unwrap();

    let reprocessed = jobs::reprocess_dead_job(&db, &job.id).await.unwrap();
    assert_eq!(reprocessed.status, JobStatus::Queued);
    assert_eq!(reprocessed.attempts, 0);
    assert!(reprocessed.last_error.is_none());
    assert!(reprocessed.worker_id.is_none());

    let events = job_events::list_job_events(&db, &job.id).await.unwrap();
    let kinds: Vec<_> = events.iter().map(|e| e.event.clone()).collect();
    assert!(kinds.contains(&JobEventKind::Requeued));
}

#[tokio::test]
async fn reprocess_dead_job_rejects_non_dead_status() {
    let db = test_db().await;
    let case_id = create_test_case(&db).await;

    let job = jobs::enqueue_job(
        &db,
        EnqueueJobInput {
            case_id,
            topic: "completed.topic".to_string(),
            kind: "completed.topic".to_string(),
            payload: serde_json::json!({}),
            max_attempts: 1,
        },
    )
    .await
    .unwrap();

    jobs::claim_next_job(&db, "completed.topic", "worker-1", Duration::from_secs(30))
        .await
        .unwrap()
        .expect("claim");
    jobs::complete_job(&db, &job.id).await.unwrap();

    let err = jobs::reprocess_dead_job(&db, &job.id)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("not dead"));
}

#[tokio::test]
async fn reprocess_dead_jobs_by_case_only_requeues_dead() {
    let db = test_db().await;
    let case_id = create_test_case(&db).await;

    async fn enqueue_and_dead(db: &DB, case_id: &RecordId, topic: &str) -> RecordId {
        let job = jobs::enqueue_job(
            db,
            EnqueueJobInput {
                case_id: case_id.clone(),
                topic: topic.to_string(),
                kind: topic.to_string(),
                payload: serde_json::json!({}),
                max_attempts: 3,
            },
        )
        .await
        .unwrap();
        jobs::claim_next_job(db, topic, "worker-1", Duration::from_secs(30))
            .await
            .unwrap()
            .expect("claim");
        jobs::dead_job(db, &job.id, "fatal").await.unwrap();
        job.id
    }

    let dead_a = enqueue_and_dead(&db, &case_id, "bulk.topic.a").await;
    let dead_b = enqueue_and_dead(&db, &case_id, "bulk.topic.b").await;

    let completed = jobs::enqueue_job(
        &db,
        EnqueueJobInput {
            case_id: case_id.clone(),
            topic: "bulk.topic.c".to_string(),
            kind: "bulk.topic.c".to_string(),
            payload: serde_json::json!({}),
            max_attempts: 1,
        },
    )
    .await
    .unwrap();
    jobs::claim_next_job(&db, "bulk.topic.c", "worker-1", Duration::from_secs(30))
        .await
        .unwrap()
        .expect("claim");
    jobs::complete_job(&db, &completed.id).await.unwrap();

    let reprocessed = jobs::reprocess_dead_jobs_by_case(&db, &case_id, None)
        .await
        .unwrap();
    assert_eq!(reprocessed.len(), 2);

    let ids: Vec<_> = reprocessed.iter().map(|j| j.id.clone()).collect();
    assert!(ids.contains(&dead_a));
    assert!(ids.contains(&dead_b));

    let still_completed = jobs::get_job(&db, &completed.id).await.unwrap().unwrap();
    assert_eq!(still_completed.status, JobStatus::Completed);
}
