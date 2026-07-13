use chrono::{DateTime, Utc};
use meada::core::{
    Artifact, Case, Evidence, ExtractorRun, Job, JobEventKind, JobStatus, LoaderPagination,
    LoaderPaginationStatus, ProcessingStatus, SessionEventLevel, SessionEventRecord, Source,
};
use meada_worker::record_id_to_string;
use serde::Serialize;
use surrealdb::types::RecordId;

#[derive(Serialize)]
pub struct Paginated<T> {
    pub items: Vec<T>,
    pub total: u64,
    pub limit: u32,
    pub offset: u32,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum EvidencesListResult {
    Paginated(Paginated<EvidenceView>),
    List(Vec<EvidenceView>),
}

#[derive(Serialize)]
pub struct SearchMatchView {
    pub field: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artifact_id: Option<String>,
}

#[derive(Serialize)]
pub struct EvidenceSearchHitView {
    pub score: f64,
    pub evidence: EvidenceView,
    pub matches: Vec<SearchMatchView>,
}

#[derive(Serialize)]
pub struct CaseView {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct SourceView {
    pub id: String,
    pub case_id: String,
    pub name: String,
    pub config: serde_json::Value,
    pub enabled: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct EvidenceView {
    pub id: String,
    pub case_id: String,
    pub parent_evidence_id: Option<String>,
    pub source_id: String,
    pub source_key: String,
    pub mime_type: Option<String>,
    pub size: u64,
    pub hash_md5: String,
    pub hash_sha1: String,
    pub hash_sha256: String,
    pub storage_key: Option<String>,
    pub storage_size: Option<u64>,
    pub storage_content_type: Option<String>,
    pub local_path: Option<String>,
    pub properties: serde_json::Value,
    pub status: ProcessingStatus,
    pub collected_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct ArtifactView {
    pub id: String,
    pub evidence_id: String,
    pub artifact_group: String,
    pub artifact_key: String,
    pub value: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct ExtractorRunView {
    pub id: String,
    pub evidence_id: String,
    pub extractor_kind: String,
    pub status: String,
    pub artifacts_count: u64,
    pub metrics_duration_ms: u64,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct SessionEventView {
    pub id: String,
    pub level: SessionEventLevel,
    pub message: String,
    pub properties: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct LoaderPaginationView {
    pub id: String,
    pub case_id: String,
    pub source_id: String,
    pub loader_run_id: String,
    pub pagination_key: String,
    pub status: LoaderPaginationStatus,
    pub items_count: u64,
    pub pages_count: u64,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct LoaderPaginationDetailView {
    #[serde(flatten)]
    pub pagination: LoaderPaginationView,
    pub events: Vec<SessionEventView>,
}

#[derive(Serialize)]
pub struct ExtractorRunDetailView {
    #[serde(flatten)]
    pub run: ExtractorRunView,
    pub events: Vec<SessionEventView>,
}

#[derive(Serialize)]
pub struct JobView {
    pub id: String,
    pub case_id: String,
    pub topic: String,
    pub kind: String,
    pub status: JobStatus,
    pub attempts: i64,
    pub max_attempts: i64,
    pub worker_id: Option<String>,
    pub leased_until: Option<DateTime<Utc>>,
    pub started_at: Option<DateTime<Utc>>,
    pub duration_ms: Option<u64>,
    pub last_error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct JobEventView {
    pub id: String,
    pub job_id: String,
    pub event: JobEventKind,
    pub payload: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct JobDetailView {
    #[serde(flatten)]
    pub job: JobView,
    pub payload: serde_json::Value,
    pub events: Vec<JobEventView>,
}

#[derive(Serialize)]
pub struct EvidenceDetailView {
    #[serde(flatten)]
    pub evidence: EvidenceView,
    pub artifacts: Vec<ArtifactView>,
    pub extractor_runs: Vec<ExtractorRunView>,
    pub children: Vec<EvidenceView>,
    pub jobs: Vec<JobView>,
}

impl From<&Case> for CaseView {
    fn from(case: &Case) -> Self {
        Self {
            id: record_id_to_string(&case.id),
            name: case.name.clone(),
            description: case.description.clone(),
            metadata: case.metadata.clone(),
            created_at: case.created_at,
            updated_at: case.updated_at,
        }
    }
}

impl From<&Source> for SourceView {
    fn from(source: &Source) -> Self {
        Self {
            id: record_id_to_string(&source.id),
            case_id: record_id_to_string(&source.case_id),
            name: source.name.clone(),
            config: serde_json::to_value(&source.config).unwrap_or(serde_json::Value::Null),
            enabled: source.enabled,
            created_at: source.created_at,
            updated_at: source.updated_at,
        }
    }
}

impl From<&Evidence> for EvidenceView {
    fn from(evidence: &Evidence) -> Self {
        Self {
            id: record_id_to_string(&evidence.id),
            case_id: record_id_to_string(&evidence.case_id),
            parent_evidence_id: evidence
                .parent_evidence_id
                .as_ref()
                .map(record_id_to_string),
            source_id: record_id_to_string(&evidence.source_id),
            source_key: evidence.source_key.clone(),
            mime_type: evidence.mime_type.clone(),
            size: evidence.size,
            hash_md5: evidence.hash_md5.clone(),
            hash_sha1: evidence.hash_sha1.clone(),
            hash_sha256: evidence.hash_sha256.clone(),
            storage_key: evidence.storage_key.clone(),
            storage_size: evidence.storage_size,
            storage_content_type: evidence.storage_content_type.clone(),
            local_path: evidence.local_path.clone(),
            properties: evidence.properties.clone(),
            status: evidence.status.clone(),
            collected_at: evidence.collected_at,
            created_at: evidence.created_at,
            updated_at: evidence.updated_at,
        }
    }
}

pub fn content_location(evidence: &EvidenceView) -> String {
    if let Some(path) = &evidence.local_path {
        format!("local:{path}")
    } else if let Some(key) = &evidence.storage_key {
        format!("blob:{key}")
    } else {
        "—".to_string()
    }
}

impl From<&Artifact> for ArtifactView {
    fn from(artifact: &Artifact) -> Self {
        Self {
            id: record_id_to_string(&artifact.id),
            evidence_id: record_id_to_string(&artifact.evidence_id),
            artifact_group: artifact.artifact_group.as_str().to_string(),
            artifact_key: artifact.artifact_key.clone(),
            value: serde_json::to_value(&artifact.value.0).unwrap_or(serde_json::Value::Null),
            created_at: artifact.created_at,
        }
    }
}

impl From<&ExtractorRun> for ExtractorRunView {
    fn from(run: &ExtractorRun) -> Self {
        Self {
            id: record_id_to_string(&run.id),
            evidence_id: record_id_to_string(&run.evidence_id),
            extractor_kind: run.extractor_kind.clone(),
            status: format!("{:?}", run.status),
            artifacts_count: run.artifacts_count,
            metrics_duration_ms: run.metrics_duration_ms,
            error: run.error.clone(),
            created_at: run.created_at,
        }
    }
}

impl From<&Job> for JobView {
    fn from(job: &Job) -> Self {
        Self {
            id: record_id_to_string(&job.id),
            case_id: record_id_to_string(&job.case_id),
            topic: job.topic.clone(),
            kind: job.kind.clone(),
            status: job.status.clone(),
            attempts: job.attempts,
            max_attempts: job.max_attempts,
            worker_id: job.worker_id.clone(),
            leased_until: job.leased_until,
            started_at: job.started_at,
            duration_ms: job.duration_ms,
            last_error: job.last_error.clone(),
            created_at: job.created_at,
            updated_at: job.updated_at,
        }
    }
}

pub fn job_detail(job: &Job, events: Vec<meada::core::JobEvent>) -> JobDetailView {
    JobDetailView {
        job: JobView::from(job),
        payload: job.payload.clone(),
        events: events.iter().map(JobEventView::from).collect(),
    }
}

impl From<&meada::core::JobEvent> for JobEventView {
    fn from(event: &meada::core::JobEvent) -> Self {
        Self {
            id: record_id_to_string(&event.id),
            job_id: record_id_to_string(&event.job_id),
            event: event.event.clone(),
            payload: event.payload.clone(),
            created_at: event.created_at,
        }
    }
}

impl From<&SessionEventRecord> for SessionEventView {
    fn from(event: &SessionEventRecord) -> Self {
        Self {
            id: record_id_to_string(&event.id),
            level: event.level,
            message: event.message.clone(),
            properties: event.properties.clone(),
            created_at: event.created_at,
        }
    }
}

impl From<&LoaderPagination> for LoaderPaginationView {
    fn from(pagination: &LoaderPagination) -> Self {
        Self {
            id: record_id_to_string(&pagination.id),
            case_id: record_id_to_string(&pagination.case_id),
            source_id: record_id_to_string(&pagination.source_id),
            loader_run_id: record_id_to_string(&pagination.loader_run_id),
            pagination_key: pagination.pagination_key.clone(),
            status: pagination.status.clone(),
            items_count: pagination.items_count,
            pages_count: pagination.pages_count,
            error: pagination.error.clone(),
            created_at: pagination.created_at,
        }
    }
}

pub fn loader_pagination_detail(
    pagination: &LoaderPagination,
    events: Vec<SessionEventRecord>,
) -> LoaderPaginationDetailView {
    LoaderPaginationDetailView {
        pagination: LoaderPaginationView::from(pagination),
        events: events.iter().map(SessionEventView::from).collect(),
    }
}

pub fn extractor_run_detail(
    run: &ExtractorRun,
    events: Vec<SessionEventRecord>,
) -> ExtractorRunDetailView {
    ExtractorRunDetailView {
        run: ExtractorRunView::from(run),
        events: events.iter().map(SessionEventView::from).collect(),
    }
}

pub fn evidence_detail(
    evidence: &Evidence,
    artifacts: Vec<Artifact>,
    extractor_runs: Vec<ExtractorRun>,
    children: Vec<Evidence>,
    jobs: Vec<Job>,
) -> EvidenceDetailView {
    EvidenceDetailView {
        evidence: EvidenceView::from(evidence),
        artifacts: artifacts.iter().map(ArtifactView::from).collect(),
        extractor_runs: extractor_runs.iter().map(ExtractorRunView::from).collect(),
        children: children.iter().map(EvidenceView::from).collect(),
        jobs: jobs.iter().map(JobView::from).collect(),
    }
}

pub fn job_references_evidence(job: &Job, evidence_id: &RecordId) -> bool {
    let needle = record_id_to_string(evidence_id);
    job.payload
        .get("evidence_id")
        .and_then(|value| value.as_str())
        .is_some_and(|value| value == needle)
}

pub fn format_artifact_value(value: &serde_json::Value) -> Vec<String> {
    if let Some(tags) = value.get("tags").and_then(|v| v.as_object()) {
        let mut lines: Vec<String> = tags
            .iter()
            .map(|(tag, entry)| {
                let val = entry
                    .get("value")
                    .and_then(|v| v.as_str())
                    .unwrap_or("—");
                let group = entry
                    .get("group")
                    .and_then(|v| v.as_str())
                    .unwrap_or("—");
                format!("{tag}: {val} ({group})")
            })
            .collect();
        lines.sort();
        lines
    } else {
        serde_json::to_string_pretty(value)
            .unwrap_or_else(|_| value.to_string())
            .lines()
            .map(str::to_string)
            .collect()
    }
}

pub fn print_json<T: Serialize>(value: &T) -> anyhow::Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}
