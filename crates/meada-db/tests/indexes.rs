use meada_core::{CreateCaseInput, EnqueueJobInput};
use meada_db::{cases, jobs, DB, DbConfig, connect};
use surrealdb::types::{Object, RecordId, Value};

async fn test_db() -> DB {
    connect(&DbConfig::memory()).await.unwrap()
}

async fn create_test_case(db: &DB) -> RecordId {
    cases::create_case(
        db,
        CreateCaseInput {
            name: "index-test".to_string(),
            description: None,
            metadata: serde_json::json!({}),
        },
    )
    .await
    .unwrap()
    .id
}

fn explain_uses_index(plan: &Value, index_name: &str) -> bool {
    let serialized = format!("{plan:?}");
    serialized.contains("IndexScan") && serialized.contains(index_name)
}

async fn explain(db: &DB, query: &str, bind: Option<Object>) -> Value {
    let mut query = db.query(query);
    if let Some(bind) = bind {
        query = query.bind(bind);
    }
    let mut response = query.await.unwrap();
    let rows: Vec<Value> = response.take(0).unwrap();
    rows.into_iter().next().unwrap_or(Value::Null)
}

#[tokio::test]
async fn critical_queries_use_expected_indexes() {
    let db = test_db().await;
    let case_id = create_test_case(&db).await;

    jobs::enqueue_job(
        &db,
        EnqueueJobInput {
            case_id: case_id.clone(),
            topic: "dispatch_evidence".to_string(),
            kind: "dispatch_evidence".to_string(),
            payload: serde_json::json!({}),
            max_attempts: 3,
        },
    )
    .await
    .unwrap();

    let job_case_status = explain(
        &db,
        "SELECT * FROM job WHERE case_id = $case_id AND status = 'Queued' EXPLAIN",
        Some(surrealdb::types::object! { case_id: case_id.clone() }),
    )
    .await;
    assert!(
        explain_uses_index(&job_case_status, "job_case_status"),
        "expected job_case_status index, got: {job_case_status:?}"
    );

    let job_lease_recovery = explain(
        &db,
        "SELECT * FROM job
         WHERE status = 'Running' AND leased_until != NONE AND leased_until < time::now()
         EXPLAIN",
        None,
    )
    .await;
    assert!(
        explain_uses_index(&job_lease_recovery, "job_lease_recovery"),
        "expected job_lease_recovery index, got: {job_lease_recovery:?}"
    );

    let evidence_source = explain(
        &db,
        "SELECT * FROM evidence WHERE source_id = type::record('source:missing') EXPLAIN",
        None,
    )
    .await;
    assert!(
        explain_uses_index(&evidence_source, "evidence_source"),
        "expected evidence_source index, got: {evidence_source:?}"
    );

    let evidence_parent = explain(
        &db,
        "SELECT * FROM evidence WHERE parent_evidence_id = type::record('evidence:missing') EXPLAIN",
        None,
    )
    .await;
    assert!(
        explain_uses_index(&evidence_parent, "evidence_parent"),
        "expected evidence_parent index, got: {evidence_parent:?}"
    );

    let evidence_root = explain(
        &db,
        "SELECT * FROM evidence WHERE root_evidence_id = type::record('evidence:missing') EXPLAIN",
        None,
    )
    .await;
    assert!(
        explain_uses_index(&evidence_root, "evidence_root"),
        "expected evidence_root index, got: {evidence_root:?}"
    );

    let artifact_root = explain(
        &db,
        "SELECT * FROM artifact WHERE root_evidence_id = type::record('evidence:missing') EXPLAIN",
        None,
    )
    .await;
    assert!(
        explain_uses_index(&artifact_root, "artifact_root"),
        "expected artifact_root index, got: {artifact_root:?}"
    );

    let mention_root = explain(
        &db,
        "SELECT * FROM mention WHERE root_evidence_id = type::record('evidence:missing') EXPLAIN",
        None,
    )
    .await;
    assert!(
        explain_uses_index(&mention_root, "mention_root"),
        "expected mention_root index, got: {mention_root:?}"
    );

    let loader_run_source_created = explain(
        &db,
        "SELECT * FROM loader_run
         WHERE source_id = type::record('source:missing')
         ORDER BY created_at DESC
         LIMIT 1
         EXPLAIN",
        None,
    )
    .await;
    assert!(
        explain_uses_index(&loader_run_source_created, "loader_run_source_created"),
        "expected loader_run_source_created index, got: {loader_run_source_created:?}"
    );

    let extractor_run_case_status = explain(
        &db,
        "SELECT * FROM extractor_run
         WHERE case_id = $case_id AND status = 'Pending'
         EXPLAIN",
        Some(surrealdb::types::object! { case_id: case_id.clone() }),
    )
    .await;
    assert!(
        explain_uses_index(&extractor_run_case_status, "extractor_run_case_status"),
        "expected extractor_run_case_status index, got: {extractor_run_case_status:?}"
    );

    let loader_pagination_run_status = explain(
        &db,
        "SELECT * FROM loader_pagination
         WHERE loader_run_id = type::record('loader_run:missing') AND status = 'Pending'
         EXPLAIN",
        None,
    )
    .await;
    assert!(
        explain_uses_index(&loader_pagination_run_status, "loader_pagination_run_status"),
        "expected loader_pagination_run_status index, got: {loader_pagination_run_status:?}"
    );
}
