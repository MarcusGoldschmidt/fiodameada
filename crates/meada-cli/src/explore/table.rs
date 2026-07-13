use meada::core::{format_bytes, Artifact, Case, Evidence, Job, Source};

use meada_api::{
    content_location, format_artifact_value, ArtifactView, CaseView, EvidenceDetailView,
    EvidenceView, JobDetailView, JobView, SourceView,
};

pub fn print_cases(cases: &[Case]) {
    println!("{:<45}  {:<24}  {}", "ID", "NAME", "CREATED");
    for case in cases {
        let view = CaseView::from(case);
        println!(
            "{:<45}  {:<24}  {}",
            view.id,
            truncate(&view.name, 24),
            view.created_at.format("%Y-%m-%d %H:%M")
        );
    }
}

pub fn print_sources(sources: &[Source]) {
    println!("{:<45}  {:<20}  {:<12}  {}", "ID", "NAME", "ENABLED", "CASE");
    for source in sources {
        let view = SourceView::from(source);
        println!(
            "{:<45}  {:<20}  {:<12}  {}",
            view.id,
            truncate(&view.name, 20),
            view.enabled,
            view.case_id
        );
    }
}

pub fn print_evidences(evidences: &[Evidence]) {
    println!(
        "{:<40}  {:<16}  {:>10}  {:<12}  {}",
        "SOURCE_KEY", "MIME", "SIZE", "STATUS", "CONTENT"
    );
    for evidence in evidences {
        let view = EvidenceView::from(evidence);
        println!(
            "{:<40}  {:<16}  {:>10}  {:<12}  {}",
            truncate(&view.source_key, 40),
            truncate(view.mime_type.as_deref().unwrap_or("—"), 16),
            format_bytes(view.size),
            format!("{:?}", view.status),
            truncate(&content_location(&view), 48),
        );
    }
}

pub fn print_evidence_detail(detail: &EvidenceDetailView) {
    let e = &detail.evidence;
    println!("evidence: {}", e.id);
    println!("  source_key: {}", e.source_key);
    println!("  mime_type:  {}", e.mime_type.as_deref().unwrap_or("—"));
    println!("  size:       {}", format_bytes(e.size));
    println!("  status:     {:?}", e.status);
    println!("  content:    {}", content_location(e));
    if let Some(path) = &e.local_path {
        println!("  local_path: {path}");
    }
    if let Some(key) = &e.storage_key {
        println!("  storage_key: {key}");
    }
    println!("  md5:        {}", e.hash_md5);
    println!("  sha1:       {}", e.hash_sha1);
    println!("  sha256:     {}", e.hash_sha256);
    println!("  properties: {}", e.properties);
    println!(
        "  collected:  {}",
        e.collected_at.format("%Y-%m-%d %H:%M:%S")
    );
    println!("  created:    {}", e.created_at.format("%Y-%m-%d %H:%M:%S"));
    println!("  updated:    {}", e.updated_at.format("%Y-%m-%d %H:%M:%S"));
    println!();
    println!("artifacts ({}):", detail.artifacts.len());
    for artifact in &detail.artifacts {
        println!(
            "  {}  {}:{}",
            artifact.id, artifact.artifact_group, artifact.artifact_key
        );
        for line in format_artifact_value(&artifact.value) {
            println!("    {line}");
        }
    }
    println!();
    println!("extractor runs ({}):", detail.extractor_runs.len());
    for run in &detail.extractor_runs {
        println!(
            "  {}  {}  {}  artifacts={}",
            run.id, run.extractor_kind, run.status, run.artifacts_count
        );
    }
    println!();
    println!("children ({}):", detail.children.len());
    for child in &detail.children {
        println!("  {}  {}", child.id, child.source_key);
    }
    println!();
    println!("jobs ({}):", detail.jobs.len());
    for job in &detail.jobs {
        println!("  {}  {}  {:?}  {}", job.id, job.topic, job.status, job.kind);
    }
}

pub fn print_artifacts(artifacts: &[Artifact]) {
    println!(
        "{:<45}  {:<12}  {:<20}  {:<45}  {}",
        "ID", "GROUP", "KEY", "EVIDENCE", "CREATED"
    );
    for artifact in artifacts {
        let view = ArtifactView::from(artifact);
        println!(
            "{:<45}  {:<12}  {:<20}  {:<45}  {}",
            view.id,
            truncate(&view.artifact_group, 12),
            truncate(&view.artifact_key, 20),
            view.evidence_id,
            view.created_at.format("%Y-%m-%d %H:%M")
        );
    }
}

pub fn print_artifact_detail(artifact: &ArtifactView) {
    println!("artifact: {}", artifact.id);
    println!("  evidence_id: {}", artifact.evidence_id);
    println!("  group:       {}", artifact.artifact_group);
    println!("  key:         {}", artifact.artifact_key);
    println!(
        "  created:     {}",
        artifact.created_at.format("%Y-%m-%d %H:%M:%S")
    );
    println!("  value:");
    for line in format_artifact_value(&artifact.value) {
        println!("    {line}");
    }
}

pub fn print_jobs(jobs: &[Job]) {
    println!(
        "{:<45}  {:<20}  {:<12}  {:>3}  {}",
        "ID", "TOPIC", "STATUS", "ATT", "ERROR"
    );
    for job in jobs {
        let view = JobView::from(job);
        println!(
            "{:<45}  {:<20}  {:<12}  {:>3}  {}",
            view.id,
            truncate(&view.topic, 20),
            format!("{:?}", view.status),
            view.attempts,
            truncate(view.last_error.as_deref().unwrap_or("—"), 40)
        );
    }
}

pub fn print_job_detail(detail: &JobDetailView) {
    let job = &detail.job;
    println!("job:     {}", job.id);
    println!("  topic:   {}", job.topic);
    println!("  kind:    {}", job.kind);
    println!("  status:  {:?}", job.status);
    println!("  attempts:{}/{}", job.attempts, job.max_attempts);
    if let Some(error) = &job.last_error {
        println!("  error:   {error}");
    }
    println!();
    println!("events ({}):", detail.events.len());
    for event in &detail.events {
        println!(
            "  {}  {:?}  {}",
            event.created_at.format("%H:%M:%S"),
            event.event,
            event.payload
        );
    }
}

fn truncate(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        value.to_string()
    } else {
        format!("{}…", value.chars().take(max.saturating_sub(1)).collect::<String>())
    }
}
