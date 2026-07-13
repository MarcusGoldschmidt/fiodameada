//! OpenTelemetry export (traces, metrics, logs) via OTLP.
//!
//! # Span conventions
//!
//! - **Public handlers** (worker, API, bus): manual `info_span!` + `.instrument(span)`.
//! - **Internal / DB functions**: `#[tracing::instrument]`.
//! - **Per-item loop ops** (`create_evidence`, `get_evidence_by_source_key`, etc.):
//!   `level = "debug"` to avoid span explosion; parent spans carry batch attrs.
//!
//! Standard attributes (dot notation, `%` for Display):
//! - Jobs: `job.id`, `job.kind`, `job.topic`, `job.attempts`, `worker_id`
//! - Domain: `case_id`, `evidence_id`, `loader_run_id`, `pagination_key`, `extractor_kind`
//! - Batch: `items_count`, `bytes_collected`, `status`

mod metrics;

pub use metrics::{
    record_evidence_persisted, record_extractor_run, record_job_processed,
};

use std::env;
use std::time::Duration;

use anyhow::Context;
use opentelemetry::KeyValue;
use opentelemetry_appender_tracing::layer::OpenTelemetryTracingBridge;
use opentelemetry::trace::TracerProvider;
use opentelemetry_otlp::{LogExporter, MetricExporter, SpanExporter};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::logs::SdkLoggerProvider;
use opentelemetry_sdk::metrics::{PeriodicReader, SdkMeterProvider};
use opentelemetry_sdk::trace::SdkTracerProvider;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Registry};

const SERVICE_VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct TelemetryGuard {
    tracer_provider: Option<SdkTracerProvider>,
    meter_provider: Option<SdkMeterProvider>,
    logger_provider: Option<SdkLoggerProvider>,
}

impl TelemetryGuard {
    pub fn shutdown(mut self) {
        if let Some(provider) = self.tracer_provider.take() {
            if let Err(err) = provider.shutdown() {
                eprintln!("failed to shutdown tracer provider: {err}");
            }
        }
        if let Some(provider) = self.meter_provider.take() {
            if let Err(err) = provider.shutdown() {
                eprintln!("failed to shutdown meter provider: {err}");
            }
        }
        if let Some(provider) = self.logger_provider.take() {
            if let Err(err) = provider.shutdown() {
                eprintln!("failed to shutdown logger provider: {err}");
            }
        }
    }
}

impl Drop for TelemetryGuard {
    fn drop(&mut self) {
        if let Some(provider) = self.tracer_provider.take() {
            let _ = provider.shutdown();
        }
        if let Some(provider) = self.meter_provider.take() {
            let _ = provider.shutdown();
        }
        if let Some(provider) = self.logger_provider.take() {
            let _ = provider.shutdown();
        }
    }
}

pub fn init(service_name: &str) -> anyhow::Result<TelemetryGuard> {
    let filter = EnvFilter::try_from_default_env()
        .or_else(|_| EnvFilter::try_new("info"))
        .context("invalid RUST_LOG / tracing filter")?;

    if !otel_export_enabled() {
        init_fmt_subscriber(filter);
        if !sdk_disabled() && !otel_endpoint_configured() {
            tracing::debug!("OpenTelemetry export disabled: no OTLP endpoint configured");
        }
        return Ok(empty_guard());
    }

    let resource = build_resource(service_name);

    let tracer_provider = init_tracer_provider(resource.clone())?;
    let meter_provider = init_meter_provider(resource.clone())?;
    let logger_provider = init_logger_provider(resource)?;

    opentelemetry::global::set_meter_provider(meter_provider.clone());

    let tracer = tracer_provider.tracer(service_name.to_string());
    let telemetry_layer = tracing_opentelemetry::layer().with_tracer(tracer);
    let log_layer = OpenTelemetryTracingBridge::new(&logger_provider);

    Registry::default()
        .with(filter)
        .with(tracing_subscriber::fmt::layer().with_writer(std::io::stderr))
        .with(telemetry_layer)
        .with(log_layer)
        .try_init()
        .ok();

    Ok(TelemetryGuard {
        tracer_provider: Some(tracer_provider),
        meter_provider: Some(meter_provider),
        logger_provider: Some(logger_provider),
    })
}

const OTEL_ENDPOINT_VARS: &[&str] = &[
    "OTEL_EXPORTER_OTLP_ENDPOINT",
    "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT",
    "OTEL_EXPORTER_OTLP_METRICS_ENDPOINT",
    "OTEL_EXPORTER_OTLP_LOGS_ENDPOINT",
];

fn init_fmt_subscriber(filter: EnvFilter) {
    Registry::default()
        .with(filter)
        .with(tracing_subscriber::fmt::layer().with_writer(std::io::stderr))
        .try_init()
        .ok();
}

fn empty_guard() -> TelemetryGuard {
    TelemetryGuard {
        tracer_provider: None,
        meter_provider: None,
        logger_provider: None,
    }
}

fn otel_export_enabled() -> bool {
    !sdk_disabled() && otel_endpoint_configured()
}

fn otel_endpoint_configured() -> bool {
    OTEL_ENDPOINT_VARS
        .iter()
        .any(|var| env_var_non_empty(var))
}

fn env_var_non_empty(name: &str) -> bool {
    env::var(name)
        .map(|value| !value.trim().is_empty())
        .unwrap_or(false)
}

fn sdk_disabled() -> bool {
    env::var("OTEL_SDK_DISABLED")
        .map(|value| value.eq_ignore_ascii_case("true") || value == "1")
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, MutexGuard};

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    struct EnvRestore {
        _lock: MutexGuard<'static, ()>,
        vars: Vec<(String, Option<String>)>,
    }

    impl EnvRestore {
        fn new() -> Self {
            Self {
                _lock: ENV_LOCK.lock().expect("env test lock"),
                vars: Vec::new(),
            }
        }

        fn set(&mut self, key: &str, value: &str) {
            self.vars.push((key.to_string(), env::var(key).ok()));
            // SAFETY: tests hold ENV_LOCK so env mutations are serialized.
            unsafe {
                env::set_var(key, value);
            }
        }

        fn unset(&mut self, key: &str) {
            self.vars.push((key.to_string(), env::var(key).ok()));
            unsafe {
                env::remove_var(key);
            }
        }
    }

    impl Drop for EnvRestore {
        fn drop(&mut self) {
            for (key, previous) in self.vars.drain(..).rev() {
                unsafe {
                    match previous {
                        Some(value) => env::set_var(&key, value),
                        None => env::remove_var(&key),
                    }
                }
            }
        }
    }

    fn clear_otel_env(env: &mut EnvRestore) {
        for var in OTEL_ENDPOINT_VARS {
            env.unset(var);
        }
        env.unset("OTEL_SDK_DISABLED");
    }

    #[test]
    fn otel_disabled_without_endpoint() {
        let mut env = EnvRestore::new();
        clear_otel_env(&mut env);
        assert!(!otel_export_enabled());
    }

    #[test]
    fn otel_enabled_with_generic_endpoint() {
        let mut env = EnvRestore::new();
        clear_otel_env(&mut env);
        env.set("OTEL_EXPORTER_OTLP_ENDPOINT", "http://127.0.0.1:4318");
        assert!(otel_export_enabled());
    }

    #[test]
    fn otel_disabled_when_sdk_disabled_even_with_endpoint() {
        let mut env = EnvRestore::new();
        clear_otel_env(&mut env);
        env.set("OTEL_EXPORTER_OTLP_ENDPOINT", "http://127.0.0.1:4318");
        env.set("OTEL_SDK_DISABLED", "true");
        assert!(!otel_export_enabled());
    }

    #[test]
    fn otel_disabled_with_empty_endpoint() {
        let mut env = EnvRestore::new();
        clear_otel_env(&mut env);
        env.set("OTEL_EXPORTER_OTLP_ENDPOINT", "   ");
        assert!(!otel_export_enabled());
    }
}

fn build_resource(service_name: &str) -> Resource {
    let name = env::var("OTEL_SERVICE_NAME").unwrap_or_else(|_| service_name.to_string());

    let mut attributes = vec![
        KeyValue::new("service.name", name),
        KeyValue::new("service.version", SERVICE_VERSION.to_string()),
    ];

    if let Ok(extra) = env::var("OTEL_RESOURCE_ATTRIBUTES") {
        for pair in extra.split(',') {
            let Some((key, value)) = pair.split_once('=') else {
                continue;
            };
            attributes.push(KeyValue::new(key.trim().to_string(), value.trim().to_string()));
        }
    } else {
        attributes.push(KeyValue::new(
            "deployment.environment",
            "development".to_string(),
        ));
    }

    Resource::builder().with_attributes(attributes).build()
}

fn init_tracer_provider(resource: Resource) -> anyhow::Result<SdkTracerProvider> {
    let exporter = SpanExporter::builder()
        .with_http()
        .build()
        .context("failed to build OTLP span exporter")?;

    Ok(SdkTracerProvider::builder()
        .with_batch_exporter(exporter)
        .with_resource(resource)
        .build())
}

fn init_meter_provider(resource: Resource) -> anyhow::Result<SdkMeterProvider> {
    let exporter = MetricExporter::builder()
        .with_http()
        .build()
        .context("failed to build OTLP metric exporter")?;

    let reader = PeriodicReader::builder(exporter)
        .with_interval(Duration::from_secs(15))
        .build();

    Ok(SdkMeterProvider::builder()
        .with_reader(reader)
        .with_resource(resource)
        .build())
}

fn init_logger_provider(resource: Resource) -> anyhow::Result<SdkLoggerProvider> {
    let exporter = LogExporter::builder()
        .with_http()
        .build()
        .context("failed to build OTLP log exporter")?;

    Ok(SdkLoggerProvider::builder()
        .with_batch_exporter(exporter)
        .with_resource(resource)
        .build())
}
