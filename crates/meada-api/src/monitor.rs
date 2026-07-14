use std::collections::HashMap;

use anyhow::Context;
use chrono::{DateTime, Utc};
use meada::core::{
    ExtractorRunStatus, JobStatus, LoaderRun, LoaderRunStatus, Source,
    KIND_DISPATCH_EVIDENCE, KIND_EXTRACT_ENTITIES, KIND_EXTRACT_RELATIONS, KIND_INDEX_EMBEDDINGS,
    KIND_LOAD_PAGINATION, KIND_RUN_EXTRACTOR, KIND_START_LOADER_RUN, KIND_UPDATE_GRAPH,
};
use meada::DB;
use meada_worker::record_id_to_string;
use serde::Serialize;
use surrealdb::types::{RecordId, SurrealValue};
use tracing::Instrument;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MonitorPhase {
    Waiting,
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct JobCounts {
    pub queued: i64,
    pub running: i64,
    pub completed: i64,
    pub dead: i64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct TopicProgress {
    #[serde(skip)]
    pub topic_key: &'static str,
    pub topic: String,
    pub queued: i64,
    pub running: i64,
    pub completed: i64,
    pub dead: i64,
}

impl TopicProgress {
    pub fn total(&self) -> i64 {
        self.queued + self.running + self.completed + self.dead
    }

    pub fn done(&self) -> i64 {
        self.completed + self.dead
    }

    pub fn label(&self) -> &str {
        &self.topic
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct KindTimingStats {
    pub kind: String,
    pub count: i64,
    pub avg_duration_ms: u64,
    pub count_last_hour: i64,
}

fn throughput_cutoff() -> DateTime<Utc> {
    Utc::now() - chrono::Duration::hours(1)
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ExtractorCounts {
    pub pending: i64,
    pub running: i64,
    pub completed: i64,
    pub failed: i64,
    pub skipped: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SourceLoaderRunView {
    pub source_id: String,
    pub source_name: String,
    pub label: String,
    pub run_id: Option<String>,
    pub status: Option<String>,
    pub active_paginations: u64,
    pub failed_paginations: u64,
}

#[derive(Debug, Clone)]
pub struct SourceMonitorInfo {
    pub id: RecordId,
    pub name: String,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct SourceLoaderRun {
    pub source_id: RecordId,
    pub source_name: String,
    pub label: String,
    pub run_id: Option<RecordId>,
    pub status: Option<LoaderRunStatus>,
    pub active_paginations: u64,
    pub failed_paginations: u64,
}

#[derive(Debug, Clone)]
pub struct MonitorSnapshot {
    pub loader_runs: Vec<SourceLoaderRun>,
    pub evidence_count: i64,
    pub jobs: JobCounts,
    pub extractors: ExtractorCounts,
    pub loader_timings: Vec<KindTimingStats>,
    pub extractor_timings: Vec<KindTimingStats>,
    pub job_timings: Vec<KindTimingStats>,
    pub topics: Vec<TopicProgress>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CaseStatusView {
    pub case_id: String,
    pub phase: MonitorPhase,
    pub evidence_count: i64,
    pub loader_runs: Vec<SourceLoaderRunView>,
    pub jobs: JobCounts,
    pub extractors: ExtractorCounts,
    pub loader_timings: Vec<KindTimingStats>,
    pub extractor_timings: Vec<KindTimingStats>,
    pub job_timings: Vec<KindTimingStats>,
    pub topics: Vec<TopicProgress>,
}

#[derive(Debug, SurrealValue)]
struct TopicStatusRow {
    topic: String,
    status: JobStatus,
    total: i64,
}

#[derive(Debug, SurrealValue)]
struct ExtractorStatusRow {
    status: ExtractorRunStatus,
    total: i64,
}

pub async fn case_status(db: &DB, case_id: &RecordId) -> anyhow::Result<CaseStatusView> {
    let span = tracing::info_span!("case_status", case_id = %record_id_to_string(case_id));
    async {
    let sources = meada::db::sources::list_sources_by_case(db, case_id)
        .await
        .context("failed to list sources")?;
    let monitor_sources: Vec<SourceMonitorInfo> = sources.iter().map(source_monitor_info).collect();
    let snapshot = refresh_snapshot(db, case_id, &monitor_sources).await?;
    let phase = derive_phase(&snapshot, sources.len());

    Ok(CaseStatusView {
        case_id: record_id_to_string(case_id),
        phase,
        evidence_count: snapshot.evidence_count,
        loader_runs: snapshot.loader_runs.iter().map(SourceLoaderRunView::from).collect(),
        jobs: snapshot.jobs,
        extractors: snapshot.extractors,
        loader_timings: snapshot.loader_timings,
        extractor_timings: snapshot.extractor_timings,
        job_timings: snapshot.job_timings,
        topics: snapshot.topics,
    })
    }
    .instrument(span)
    .await
}

pub fn source_monitor_info(source: &Source) -> SourceMonitorInfo {
    SourceMonitorInfo {
        id: source.id.clone(),
        name: source.name.clone(),
        label: source.config.loader_kind().to_string(),
    }
}

pub async fn refresh_snapshot(
    db: &DB,
    case_id: &RecordId,
    sources: &[SourceMonitorInfo],
) -> anyhow::Result<MonitorSnapshot> {
    let span = tracing::info_span!(
        "refresh_snapshot",
        case_id = %record_id_to_string(case_id),
        sources_count = sources.len(),
    );
    async {
    let mut snapshot = MonitorSnapshot::default();

    for source in sources {
        let loader_run = meada::db::loader_runs::get_latest_loader_run(db, &source.id).await?;
        let mut entry = SourceLoaderRun {
            source_id: source.id.clone(),
            source_name: source.name.clone(),
            label: source.label.clone(),
            run_id: None,
            status: None,
            active_paginations: 0,
            failed_paginations: 0,
        };

        if let Some(run) = loader_run {
            entry.run_id = Some(run.id.clone());
            entry.status = Some(run.status.clone());

            if matches!(
                run.status,
                LoaderRunStatus::Running | LoaderRunStatus::Completed
            ) {
                entry.active_paginations =
                    meada::db::loader_paginations::count_active_loader_paginations(db, &run.id)
                        .await?;
                entry.failed_paginations =
                    meada::db::loader_paginations::count_failed_loader_paginations(db, &run.id)
                        .await?;
            }
        }

        snapshot.loader_runs.push(entry);
    }

    snapshot.evidence_count = count_evidences_by_case(db, case_id).await?;
    snapshot.jobs = fetch_job_counts(db, case_id).await?;
    snapshot.extractors = fetch_extractor_counts(db, case_id).await?;
    snapshot.loader_timings = fetch_loader_timings(db, case_id, sources).await?;
    snapshot.extractor_timings = fetch_extractor_timings(db, case_id).await?;
    snapshot.job_timings = fetch_job_timings(db, case_id).await?;
    snapshot.topics = fetch_topic_progress(db, case_id).await?;

    Ok(snapshot)
    }
    .instrument(span)
    .await
}

pub fn derive_phase(snapshot: &MonitorSnapshot, source_count: usize) -> MonitorPhase {
    if snapshot.loader_runs.iter().any(|run| {
        matches!(
            run.status,
            Some(LoaderRunStatus::Failed) | Some(LoaderRunStatus::Cancelled)
        )
    }) {
        return MonitorPhase::Failed;
    }

    if all_runs_terminal(snapshot, source_count) && pipeline_idle(snapshot) {
        return MonitorPhase::Done;
    }

    if snapshot.loader_runs.iter().any(|run| {
        matches!(
            run.status,
            Some(LoaderRunStatus::Running) | Some(LoaderRunStatus::Completed)
        )
    }) {
        return MonitorPhase::Running;
    }

    MonitorPhase::Waiting
}

fn pipeline_idle(snapshot: &MonitorSnapshot) -> bool {
    let jobs_active = snapshot.jobs.queued + snapshot.jobs.running;
    let extractors_active = snapshot.extractors.pending + snapshot.extractors.running;
    jobs_active == 0 && extractors_active == 0
}

fn all_runs_terminal(snapshot: &MonitorSnapshot, source_count: usize) -> bool {
    source_count > 0
        && snapshot.loader_runs.len() == source_count
        && snapshot
            .loader_runs
            .iter()
            .all(|run| matches!(run.status, Some(LoaderRunStatus::Completed)))
}

impl From<&SourceLoaderRun> for SourceLoaderRunView {
    fn from(run: &SourceLoaderRun) -> Self {
        Self {
            source_id: record_id_to_string(&run.source_id),
            source_name: run.source_name.clone(),
            label: run.label.clone(),
            run_id: run.run_id.as_ref().map(record_id_to_string),
            status: run.status.as_ref().map(status_label).map(str::to_string),
            active_paginations: run.active_paginations,
            failed_paginations: run.failed_paginations,
        }
    }
}

impl Default for MonitorSnapshot {
    fn default() -> Self {
        Self {
            loader_runs: Vec::new(),
            evidence_count: 0,
            jobs: JobCounts::default(),
            extractors: ExtractorCounts::default(),
            loader_timings: Vec::new(),
            extractor_timings: Vec::new(),
            job_timings: Vec::new(),
            topics: vec![
                topic_slot(KIND_START_LOADER_RUN, "start_loader_run"),
                topic_slot(KIND_LOAD_PAGINATION, "load_pagination"),
                topic_slot(KIND_DISPATCH_EVIDENCE, "dispatch_evidence"),
                topic_slot(KIND_RUN_EXTRACTOR, "run_extractor"),
                topic_slot(KIND_INDEX_EMBEDDINGS, "index_embeddings"),
                topic_slot(KIND_EXTRACT_ENTITIES, "extract_entities"),
                topic_slot(KIND_EXTRACT_RELATIONS, "extract_relations"),
                topic_slot(KIND_UPDATE_GRAPH, "update_graph"),
            ],
        }
    }
}

fn topic_slot(topic_key: &'static str, topic: &str) -> TopicProgress {
    TopicProgress {
        topic_key,
        topic: topic.to_string(),
        ..Default::default()
    }
}

pub fn status_label(status: &LoaderRunStatus) -> &'static str {
    match status {
        LoaderRunStatus::Running => "running",
        LoaderRunStatus::Completed => "completed",
        LoaderRunStatus::Failed => "failed",
        LoaderRunStatus::Cancelled => "cancelled",
    }
}

pub fn job_status_bucket(status: &JobStatus) -> Option<&'static str> {
    match status {
        JobStatus::Queued => Some("queued"),
        JobStatus::Running | JobStatus::Retrying => Some("running"),
        JobStatus::Completed | JobStatus::Skipped | JobStatus::Cancelled => Some("completed"),
        JobStatus::Dead => Some("dead"),
    }
}

pub fn extractor_status_bucket(status: &ExtractorRunStatus) -> Option<&'static str> {
    match status {
        ExtractorRunStatus::Pending => Some("pending"),
        ExtractorRunStatus::Running => Some("running"),
        ExtractorRunStatus::Completed => Some("completed"),
        ExtractorRunStatus::Failed => Some("failed"),
        ExtractorRunStatus::Skipped => Some("skipped"),
    }
}

#[tracing::instrument(skip(db), fields(case_id = ?case_id))]
async fn count_evidences_by_case(db: &DB, case_id: &RecordId) -> anyhow::Result<i64> {
    let mut response = db
        .query("SELECT count() AS total FROM evidence WHERE case_id = $case_id GROUP ALL")
        .bind(surrealdb::types::object! {
            case_id: case_id.clone(),
        })
        .await
        .context("failed to count evidences")?;

    let total: Option<i64> = response.take((0, "total"))?;
    Ok(total.unwrap_or(0))
}

#[tracing::instrument(skip(db), fields(case_id = ?case_id))]
async fn fetch_job_counts(db: &DB, case_id: &RecordId) -> anyhow::Result<JobCounts> {
    let mut response = db
        .query(
            "SELECT status, count() AS total FROM job WHERE case_id = $case_id GROUP BY status",
        )
        .bind(surrealdb::types::object! {
            case_id: case_id.clone(),
        })
        .await
        .context("failed to count jobs by status")?;

    #[derive(Debug, SurrealValue)]
    struct JobStatusRow {
        status: JobStatus,
        total: i64,
    }

    let rows: Vec<JobStatusRow> = response.take(0)?;
    let mut counts = JobCounts::default();

    for row in rows {
        match job_status_bucket(&row.status) {
            Some("queued") => counts.queued += row.total,
            Some("running") => counts.running += row.total,
            Some("completed") => counts.completed += row.total,
            Some("dead") => counts.dead += row.total,
            _ => {}
        }
    }

    Ok(counts)
}

#[tracing::instrument(skip(db), fields(case_id = ?case_id))]
async fn fetch_extractor_counts(db: &DB, case_id: &RecordId) -> anyhow::Result<ExtractorCounts> {
    let mut response = db
        .query(
            "SELECT status, count() AS total FROM extractor_run WHERE case_id = $case_id GROUP BY status",
        )
        .bind(surrealdb::types::object! {
            case_id: case_id.clone(),
        })
        .await
        .context("failed to count extractor runs")?;

    let rows: Vec<ExtractorStatusRow> = response.take(0)?;
    let mut counts = ExtractorCounts::default();

    for row in rows {
        match extractor_status_bucket(&row.status) {
            Some("pending") => counts.pending += row.total,
            Some("running") => counts.running += row.total,
            Some("completed") => counts.completed += row.total,
            Some("failed") => counts.failed += row.total,
            Some("skipped") => counts.skipped += row.total,
            _ => {}
        }
    }

    Ok(counts)
}

#[tracing::instrument(skip(db, sources), fields(case_id = ?case_id))]
async fn fetch_loader_timings(
    db: &DB,
    case_id: &RecordId,
    sources: &[SourceMonitorInfo],
) -> anyhow::Result<Vec<KindTimingStats>> {
    let mut response = db
        .query(
            "SELECT * FROM loader_run WHERE case_id = $case_id AND status = $status AND finished_at != NONE",
        )
        .bind(surrealdb::types::object! {
            case_id: case_id.clone(),
            status: LoaderRunStatus::Completed,
        })
        .await
        .context("failed to fetch completed loader runs")?;

    let runs: Vec<LoaderRun> = response.take(0)?;

    let kind_by_source: HashMap<String, &str> = sources
        .iter()
        .map(|s| (record_id_to_string(&s.id), s.label.as_str()))
        .collect();

    let cutoff = throughput_cutoff();
    let mut totals: HashMap<String, (i64, i64, i64)> = HashMap::new();

    for run in runs {
        let source_key = record_id_to_string(&run.source_id);
        let Some(kind) = kind_by_source.get(&source_key) else {
            continue;
        };

        let finished_at = run.finished_at.context("completed loader run missing finished_at")?;
        let duration_ms = (finished_at - run.started_at).num_milliseconds().max(0) as i64;
        let entry = totals.entry((*kind).to_string()).or_insert((0, 0, 0));
        entry.0 += duration_ms;
        entry.1 += 1;
        if finished_at >= cutoff {
            entry.2 += 1;
        }
    }

    let mut timings: Vec<KindTimingStats> = totals
        .into_iter()
        .map(|(kind, (total_ms, count, count_last_hour))| KindTimingStats {
            kind,
            count,
            avg_duration_ms: (total_ms / count) as u64,
            count_last_hour,
        })
        .collect();

    timings.sort_by(|a, b| a.kind.cmp(&b.kind));
    Ok(timings)
}

#[tracing::instrument(skip(db), fields(case_id = ?case_id))]
async fn fetch_extractor_timings(db: &DB, case_id: &RecordId) -> anyhow::Result<Vec<KindTimingStats>> {
    let cutoff = throughput_cutoff();
    let mut response = db
        .query(
            "SELECT extractor_kind, count() AS count, math::mean(metrics_duration_ms) AS avg_ms,
                    count(IF finished_at >= $cutoff THEN true END) AS count_last_hour
             FROM extractor_run
             WHERE case_id = $case_id AND status = $status
             GROUP BY extractor_kind",
        )
        .bind(surrealdb::types::object! {
            case_id: case_id.clone(),
            status: ExtractorRunStatus::Completed,
            cutoff: cutoff,
        })
        .await
        .context("failed to fetch extractor timings")?;

    #[derive(Debug, SurrealValue)]
    struct ExtractorTimingRow {
        extractor_kind: String,
        count: i64,
        avg_ms: f64,
        count_last_hour: i64,
    }

    let rows: Vec<ExtractorTimingRow> = response.take(0)?;
    let mut timings: Vec<KindTimingStats> = rows
        .into_iter()
        .map(|row| KindTimingStats {
            kind: row.extractor_kind,
            count: row.count,
            avg_duration_ms: row.avg_ms.round().max(0.0) as u64,
            count_last_hour: row.count_last_hour,
        })
        .collect();

    timings.sort_by(|a, b| a.kind.cmp(&b.kind));
    Ok(timings)
}

#[tracing::instrument(skip(db), fields(case_id = ?case_id))]
async fn fetch_job_timings(db: &DB, case_id: &RecordId) -> anyhow::Result<Vec<KindTimingStats>> {
    let cutoff = throughput_cutoff();
    let mut response = db
        .query(
            "SELECT kind, count() AS count, math::mean(duration_ms) AS avg_ms,
                    count(IF updated_at >= $cutoff THEN true END) AS count_last_hour
             FROM job
             WHERE case_id = $case_id
               AND status IN ['Completed', 'Skipped']
               AND duration_ms != NONE
             GROUP BY kind",
        )
        .bind(surrealdb::types::object! {
            case_id: case_id.clone(),
            cutoff: cutoff,
        })
        .await
        .context("failed to fetch job timings")?;

    #[derive(Debug, SurrealValue)]
    struct JobTimingRow {
        kind: String,
        count: i64,
        avg_ms: f64,
        count_last_hour: i64,
    }

    let rows: Vec<JobTimingRow> = response.take(0)?;
    let mut timings: Vec<KindTimingStats> = rows
        .into_iter()
        .map(|row| KindTimingStats {
            kind: row.kind,
            count: row.count,
            avg_duration_ms: row.avg_ms.round().max(0.0) as u64,
            count_last_hour: row.count_last_hour,
        })
        .collect();

    timings.sort_by(|a, b| a.kind.cmp(&b.kind));
    Ok(timings)
}

#[tracing::instrument(skip(db), fields(case_id = ?case_id))]
async fn fetch_topic_progress(db: &DB, case_id: &RecordId) -> anyhow::Result<Vec<TopicProgress>> {
    let mut response = db
        .query(
            "SELECT topic, status, count() AS total FROM job WHERE case_id = $case_id GROUP BY topic, status",
        )
        .bind(surrealdb::types::object! {
            case_id: case_id.clone(),
        })
        .await
        .context("failed to count jobs by topic")?;

    let rows: Vec<TopicStatusRow> = response.take(0)?;
    let mut progress = MonitorSnapshot::default().topics;

    for row in rows {
        if let Some(slot) = progress.iter_mut().find(|p| p.topic_key == row.topic) {
            match job_status_bucket(&row.status) {
                Some("queued") => slot.queued += row.total,
                Some("running") => slot.running += row.total,
                Some("completed") => slot.completed += row.total,
                Some("dead") => slot.dead += row.total,
                _ => {}
            }
        }
    }

    Ok(progress)
}
