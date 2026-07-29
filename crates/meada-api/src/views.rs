use chrono::{DateTime, Utc};
use meada::core::{
    Artifact, Case, Chunk, Evidence, ExtractorRun, Job, JobEventKind, JobStatus, LlmTraceSummary,
    LoaderPagination, LoaderPaginationStatus, Mention, ProcessingStatus, Relation, RelationView,
    SessionEventLevel, SessionEventRecord, Source,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artifact_group: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artifact_key: Option<String>,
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
    pub root_evidence_id: Option<String>,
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
    pub root_evidence_id: Option<String>,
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
    pub llm_traces: Vec<LlmTraceSummary>,
}

#[derive(Serialize)]
pub struct ChunkView {
    pub id: String,
    pub chunk_index: u32,
    pub text: String,
    pub span_start: u32,
    pub span_end: u32,
    pub source_kind: String,
    pub artifact_id: Option<String>,
    pub has_embedding: bool,
    pub embedding_model: Option<String>,
}

#[derive(Serialize)]
pub struct EvidenceMentionView {
    pub id: String,
    pub entity_id: String,
    pub entity_type: String,
    pub entity_display_name: String,
    pub artifact_id: Option<String>,
    pub root_evidence_id: Option<String>,
    pub span_text: Option<String>,
    pub span_start: Option<u32>,
    pub span_end: Option<u32>,
    pub confidence: Option<f64>,
    pub extractor: String,
}

#[derive(Serialize)]
pub struct EvidenceDetailView {
    #[serde(flatten)]
    pub evidence: EvidenceView,
    pub artifacts: Vec<ArtifactView>,
    pub extractor_runs: Vec<ExtractorRunView>,
    pub children: Vec<EvidenceView>,
    pub jobs: Vec<JobView>,
    pub chunks: Vec<ChunkView>,
    pub mentions: Vec<EvidenceMentionView>,
    pub relations: Vec<RelationView>,
    pub llm_traces: Vec<LlmTraceSummary>,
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
            root_evidence_id: evidence
                .root_evidence_id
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
            root_evidence_id: artifact
                .root_evidence_id
                .as_ref()
                .map(record_id_to_string),
            artifact_group: artifact.artifact_group.as_str().to_string(),
            artifact_key: artifact.artifact_key.clone(),
            value: serde_json::to_value(&artifact.value.0).unwrap_or(serde_json::Value::Null),
            created_at: artifact.created_at,
        }
    }
}

impl From<&Chunk> for ChunkView {
    fn from(chunk: &Chunk) -> Self {
        Self {
            id: record_id_to_string(&chunk.id),
            chunk_index: chunk.chunk_index,
            text: chunk.text.clone(),
            span_start: chunk.span_start,
            span_end: chunk.span_end,
            source_kind: chunk.source_kind.clone(),
            artifact_id: chunk
                .artifact_id
                .as_ref()
                .map(record_id_to_string),
            has_embedding: chunk.embedding.is_some(),
            embedding_model: chunk.embedding_model.clone(),
        }
    }
}

pub fn relation_view(relation: &Relation) -> RelationView {
    RelationView {
        id: record_id_to_string(&relation.id),
        kind: relation.kind.clone(),
        from_id: record_id_to_string(&relation.from_id),
        to_id: record_id_to_string(&relation.to_id),
        evidence_ids: relation
            .evidence_ids
            .iter()
            .map(record_id_to_string)
            .collect(),
        mention_ids: relation
            .mention_ids
            .iter()
            .map(record_id_to_string)
            .collect(),
        confidence: relation.confidence,
        review_status: relation.review_status.clone(),
        justification: relation.justification.clone(),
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

pub fn job_detail(
    job: &Job,
    events: Vec<meada::core::JobEvent>,
    llm_traces: Vec<LlmTraceSummary>,
) -> JobDetailView {
    JobDetailView {
        job: JobView::from(job),
        payload: job.payload.clone(),
        events: events.iter().map(JobEventView::from).collect(),
        llm_traces,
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
    chunks: Vec<Chunk>,
    mentions: Vec<EvidenceMentionView>,
    relations: Vec<Relation>,
    llm_traces: Vec<LlmTraceSummary>,
) -> EvidenceDetailView {
    EvidenceDetailView {
        evidence: EvidenceView::from(evidence),
        artifacts: artifacts.iter().map(ArtifactView::from).collect(),
        extractor_runs: extractor_runs.iter().map(ExtractorRunView::from).collect(),
        children: children.iter().map(EvidenceView::from).collect(),
        jobs: jobs.iter().map(JobView::from).collect(),
        chunks: chunks.iter().map(ChunkView::from).collect(),
        mentions,
        relations: relations.iter().map(relation_view).collect(),
        llm_traces,
    }
}

pub fn mention_view(mention: &Mention, entity_type: &str, entity_display_name: &str) -> EvidenceMentionView {
    EvidenceMentionView {
        id: record_id_to_string(&mention.id),
        entity_id: record_id_to_string(&mention.entity_id),
        entity_type: entity_type.to_string(),
        entity_display_name: entity_display_name.to_string(),
        artifact_id: mention
            .artifact_id
            .as_ref()
            .map(record_id_to_string),
        root_evidence_id: mention
            .root_evidence_id
            .as_ref()
            .map(record_id_to_string),
        span_text: mention.span_text.clone(),
        span_start: mention.span_start,
        span_end: mention.span_end,
        confidence: mention.confidence,
        extractor: mention.extractor.clone(),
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
