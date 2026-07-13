use std::sync::OnceLock;

use opentelemetry::metrics::{Counter, Histogram};
use opentelemetry::{KeyValue, global};

struct JobMetrics {
    processed: Counter<u64>,
    duration_ms: Histogram<f64>,
}

struct EvidenceMetrics {
    persisted: Counter<u64>,
}

struct ExtractorMetrics {
    runs: Counter<u64>,
}

static JOB_METRICS: OnceLock<JobMetrics> = OnceLock::new();
static EVIDENCE_METRICS: OnceLock<EvidenceMetrics> = OnceLock::new();
static EXTRACTOR_METRICS: OnceLock<ExtractorMetrics> = OnceLock::new();

fn job_metrics() -> &'static JobMetrics {
    JOB_METRICS.get_or_init(|| {
        let meter = global::meter("meada");
        JobMetrics {
            processed: meter
                .u64_counter("meada.jobs.processed")
                .with_description("Jobs processed by the pipeline")
                .build(),
            duration_ms: meter
                .f64_histogram("meada.jobs.duration_ms")
                .with_description("Job processing duration in milliseconds")
                .with_unit("ms")
                .build(),
        }
    })
}

fn evidence_metrics() -> &'static EvidenceMetrics {
    EVIDENCE_METRICS.get_or_init(|| {
        let meter = global::meter("meada");
        EvidenceMetrics {
            persisted: meter
                .u64_counter("meada.evidences.persisted")
                .with_description("Evidences persisted by loaders")
                .build(),
        }
    })
}

fn extractor_metrics() -> &'static ExtractorMetrics {
    EXTRACTOR_METRICS.get_or_init(|| {
        let meter = global::meter("meada");
        ExtractorMetrics {
            runs: meter
                .u64_counter("meada.extractor.runs")
                .with_description("Extractor runs completed")
                .build(),
        }
    })
}

pub fn record_job_processed(job_kind: &str, status: &str, duration_ms: u64) {
    let metrics = job_metrics();
    let attributes = [
        KeyValue::new("job_kind", job_kind.to_string()),
        KeyValue::new("status", status.to_string()),
    ];
    metrics.processed.add(1, &attributes);
    metrics
        .duration_ms
        .record(duration_ms as f64, &[KeyValue::new("job_kind", job_kind.to_string())]);
}

pub fn record_evidence_persisted(source_kind: &str, count: u64) {
    if count == 0 {
        return;
    }
    evidence_metrics().persisted.add(
        count,
        &[KeyValue::new("source_kind", source_kind.to_string())],
    );
}

pub fn record_extractor_run(extractor_kind: &str, status: &str) {
    extractor_metrics().runs.add(
        1,
        &[
            KeyValue::new("extractor_kind", extractor_kind.to_string()),
            KeyValue::new("status", status.to_string()),
        ],
    );
}
