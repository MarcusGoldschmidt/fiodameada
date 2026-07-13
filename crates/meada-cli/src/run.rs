use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, bail};
use clap::{ArgGroup, Parser};
use meada::bus::SurrealBusConfig;
use meada::core::{LoaderRunStatus, Source, StartLoaderRunPayload};
use meada::{BusConfig, DbConfig, Meada, MeadaConfig, MessageBus, StorageConfig, WorkerConfig};
use meada_worker::{StartLoaderRunMessage, record_id_to_string};
use tokio::fs;

use crate::case_file::CaseFile;
use crate::config::{DEFAULT_CASE, DEFAULT_DATA_DIR, blobs_path, db_path};
use crate::http::HttpServeArgs;
use crate::sync::{get_or_create_case, get_or_create_folder_source, get_or_create_source_by_name};
use crate::tui::{
    MonitorApp, MonitorPhase, SourceMonitorInfo, make_monitor_context, run_monitor,
    run_text_monitor,
};
use crate::util::{format_record_id, should_keep_server_alive, should_use_tui};

#[derive(Parser)]
#[command(group(
    ArgGroup::new("source_mode")
        .required(true)
        .args(["folder", "config"])
        .multiple(false)
))]
pub struct RunArgs {
    /// Folder path to ingest
    #[arg(long, conflicts_with = "config")]
    folder: Option<PathBuf>,

    /// YAML file defining case and sources
    #[arg(long, conflicts_with = "folder")]
    config: Option<PathBuf>,

    /// Persist DB and blobs to this directory (`db/` and `blobs/` subdirs)
    #[arg(long, default_value = DEFAULT_DATA_DIR)]
    data_dir: PathBuf,

    /// Name for the created case (folder mode only)
    #[arg(long, default_value = DEFAULT_CASE, requires = "folder")]
    case_name: String,

    /// Name for the created source (folder mode only)
    #[arg(long, default_value = "folder", requires = "folder")]
    source_name: String,

    /// Disable terminal UI (plain text output)
    #[arg(long)]
    no_tui: bool,

    /// Copy source files into blob storage instead of referencing original paths
    #[arg(long, default_value_t = false, requires = "folder")]
    copy_blobs: bool,

    #[command(flatten)]
    http: HttpServeArgs,
}

pub async fn run(args: RunArgs) -> anyhow::Result<()> {
    validate_args(&args).await?;

    let meada = build_meada(&args.data_dir).await?;

    meada
        .register_workers(WorkerConfig::default())
        .await
        .context("failed to register workers")?;

    let (case_name, case_id, sources_to_run, monitor_sources) = if let Some(folder) = &args.folder {
        run_folder_mode(&meada, &args, folder).await?
    } else {
        run_config_mode(&meada, args.config.as_ref().expect("config required")).await?
    };

    publish_loader_runs_if_missing(&meada, &case_id, &sources_to_run).await?;

    let server = args.http.start(meada.db.clone(), &args.data_dir).await?;

    let use_tui = should_use_tui(args.no_tui);
    let keep_alive = should_keep_server_alive(args.no_tui, args.http.enabled());
    let monitor_ctx = make_monitor_context(
        case_name,
        case_id,
        monitor_sources,
        keep_alive,
        server.as_ref().map(|s| s.url()),
    );
    let monitor_app = MonitorApp::new(monitor_ctx);

    let final_app = if use_tui {
        run_monitor(&meada, monitor_app).await?
    } else {
        run_text_monitor(&meada, monitor_app).await?
    };

    HttpServeArgs::shutdown(server).await;

    print_summary(&final_app)?;
    exit_code(&final_app)
}

async fn publish_loader_runs_if_missing(
    meada: &Meada,
    case_id: &surrealdb::types::RecordId,
    sources: &[Source],
) -> anyhow::Result<()> {
    for source in sources {
        if meada::db::loader_runs::get_latest_loader_run(&meada.db, &source.id)
            .await
            .with_context(|| format!("failed to look up loader run for source {}", source.name))?
            .is_some()
        {
            eprintln!("source {}: reusing existing loader run", source.name);
            continue;
        }

        meada
            .bus
            .publish(StartLoaderRunMessage(StartLoaderRunPayload {
                case_id: record_id_to_string(case_id),
                source_id: record_id_to_string(&source.id),
            }))
            .await
            .with_context(|| {
                format!(
                    "failed to publish start_loader_run for source {}",
                    source.name
                )
            })?;
    }

    Ok(())
}

async fn run_folder_mode(
    meada: &Meada,
    args: &RunArgs,
    folder: &PathBuf,
) -> anyhow::Result<(
    String,
    surrealdb::types::RecordId,
    Vec<Source>,
    Vec<SourceMonitorInfo>,
)> {
    let case = get_or_create_case(
        &meada.db,
        meada::core::CreateCaseInput {
            name: args.case_name.clone(),
            description: None,
            metadata: serde_json::json!({}),
        },
    )
    .await?;

    let folder_path = folder
        .canonicalize()
        .unwrap_or(folder.clone())
        .to_string_lossy()
        .into_owned();

    let source = get_or_create_folder_source(
        &meada.db,
        case.id.clone(),
        &folder_path,
        args.source_name.clone(),
        args.copy_blobs,
    )
    .await?;

    let monitor = source_monitor_info(&source, &folder_path);

    Ok((
        args.case_name.clone(),
        case.id,
        vec![source.clone()],
        vec![monitor],
    ))
}

async fn run_config_mode(
    meada: &Meada,
    config_path: &PathBuf,
) -> anyhow::Result<(
    String,
    surrealdb::types::RecordId,
    Vec<Source>,
    Vec<SourceMonitorInfo>,
)> {
    let case_file = CaseFile::load(config_path).await?;

    let case = get_or_create_case(&meada.db, case_file.case_input()).await?;

    let mut all_sources = Vec::new();
    for entry in &case_file.sources {
        let input = case_file.source_input(entry, &case.id);
        let source = get_or_create_source_by_name(&meada.db, input).await?;
        all_sources.push((entry, source));
    }

    let enabled: Vec<_> = all_sources
        .iter()
        .filter(|(entry, _)| entry.enabled)
        .collect();

    if enabled.is_empty() {
        bail!("no enabled sources in config file");
    }

    let sources_to_run: Vec<Source> = enabled.iter().map(|(_, source)| source.clone()).collect();
    let monitor_sources: Vec<SourceMonitorInfo> = enabled
        .iter()
        .map(|(entry, source)| source_monitor_info(source, &entry.spec.label()))
        .collect();

    Ok((
        case_file.case.name.clone(),
        case.id,
        sources_to_run,
        monitor_sources,
    ))
}

fn source_monitor_info(source: &Source, label: &str) -> SourceMonitorInfo {
    SourceMonitorInfo {
        id: source.id.clone(),
        name: source.name.clone(),
        label: label.to_string(),
    }
}

async fn validate_args(args: &RunArgs) -> anyhow::Result<()> {
    if args.folder.is_some() {
        let folder = args.folder.as_ref().expect("folder");
        let metadata = fs::metadata(folder)
            .await
            .with_context(|| format!("folder not found: {}", folder.display()))?;

        if !metadata.is_dir() {
            bail!("--folder must be a directory: {}", folder.display());
        }
    }

    if let Some(config) = &args.config {
        let metadata = fs::metadata(config)
            .await
            .with_context(|| format!("config file not found: {}", config.display()))?;

        if !metadata.is_file() {
            bail!("--config must be a file: {}", config.display());
        }
    }

    ensure_data_dirs(&args.data_dir).await
}

async fn ensure_data_dirs(data_dir: &PathBuf) -> anyhow::Result<()> {
    let db = db_path(data_dir);
    fs::create_dir_all(&db)
        .await
        .with_context(|| format!("failed to create {}", db.display()))?;
    let blobs = blobs_path(data_dir);
    fs::create_dir_all(&blobs)
        .await
        .with_context(|| format!("failed to create {}", blobs.display()))?;
    Ok(())
}

async fn build_meada(data_dir: &PathBuf) -> anyhow::Result<Meada> {
    MeadaConfig {
        db: DbConfig::filesystem(db_path(data_dir)),
        bus: BusConfig::surreal(SurrealBusConfig {
            poll_interval: Duration::from_millis(10),
            ..Default::default()
        }),
        storage: StorageConfig::Filesystem {
            root: blobs_path(data_dir),
        },
    }
    .build()
    .await
    .context("failed to build meada runtime")
}

fn print_summary(app: &MonitorApp) -> anyhow::Result<()> {
    let snapshot = &app.snapshot;

    println!();
    println!(
        "case:     {} ({})",
        format_record_id(&app.ctx.case_id),
        app.ctx.case_name
    );

    for run in &snapshot.loader_runs {
        let run_status = run
            .status
            .as_ref()
            .map(|s| match s {
                LoaderRunStatus::Running => "running",
                LoaderRunStatus::Completed => "completed",
                LoaderRunStatus::Failed => "failed",
                LoaderRunStatus::Cancelled => "cancelled",
            })
            .unwrap_or("unknown");

        let run_id = run
            .run_id
            .as_ref()
            .map(format_record_id)
            .unwrap_or_else(|| "—".to_string());

        println!(
            "source:   {} ({}) → {}",
            format_record_id(&run.source_id),
            run.source_name,
            run.label
        );
        println!("run:      {run_id} {run_status}");
    }

    println!("evidence: {} items", snapshot.evidence_count);
    println!(
        "jobs:     queued {} running {} completed {} dead {}",
        snapshot.jobs.queued, snapshot.jobs.running, snapshot.jobs.completed, snapshot.jobs.dead
    );
    println!(
        "extract:  pending {} running {} completed {} failed {}",
        snapshot.extractors.pending,
        snapshot.extractors.running,
        snapshot.extractors.completed,
        snapshot.extractors.failed
    );

    if !snapshot.loader_timings.is_empty() {
        println!(
            "loaders:  {}",
            timing_summary_line(&snapshot.loader_timings)
        );
    }
    if !snapshot.extractor_timings.is_empty() {
        println!(
            "extract:  {}",
            timing_summary_line(&snapshot.extractor_timings)
        );
    }

    println!("phase:    {:?}", app.phase);

    Ok(())
}

fn timing_summary_line(timings: &[meada_api::KindTimingStats]) -> String {
    timings
        .iter()
        .map(|entry| {
            format!(
                "{} {} avg ({} runs)",
                entry.kind,
                format_avg_ms(entry.avg_duration_ms),
                entry.count
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn format_avg_ms(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms}ms")
    } else {
        format!("{:.1}s", ms as f64 / 1000.0)
    }
}

fn exit_code(app: &MonitorApp) -> anyhow::Result<()> {
    match app.phase {
        MonitorPhase::Done => Ok(()),
        MonitorPhase::Quit => Ok(()),
        MonitorPhase::Failed => bail!("loader run failed or was cancelled"),
        MonitorPhase::Waiting | MonitorPhase::Running => {
            bail!("pipeline did not reach a terminal state")
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crate::cli::Cli;
    use clap::CommandFactory;

    use super::*;

    #[test]
    fn cli_help_works() {
        Cli::command().debug_assert();
    }

    #[test]
    fn folder_and_config_conflict() {
        let err =
            Cli::try_parse_from(["meada", "run", "--folder", "/tmp", "--config", "case.yaml"])
                .err()
                .expect("expected parse error");

        assert!(err.to_string().contains("cannot be used with"));
    }

    #[test]
    fn requires_folder_or_config() {
        let err = Cli::try_parse_from(["meada", "run"])
            .err()
            .expect("expected parse error");
        assert!(err.to_string().contains("required"));
    }

    #[test]
    fn folder_mode_parses() {
        let cli = Cli::try_parse_from(["meada", "run", "--folder", "/tmp/data"]).unwrap();
        let crate::cli::Commands::Run(args) = cli.command else {
            panic!("expected run command");
        };
        assert_eq!(args.folder, Some(PathBuf::from("/tmp/data")));
        assert!(args.config.is_none());
    }

    #[test]
    fn config_mode_parses() {
        let cli = Cli::try_parse_from(["meada", "run", "--config", "case.yaml"]).unwrap();
        let crate::cli::Commands::Run(args) = cli.command else {
            panic!("expected run command");
        };
        assert_eq!(args.config, Some(PathBuf::from("case.yaml")));
        assert!(args.folder.is_none());
    }

    #[test]
    fn http_serve_enabled_by_default() {
        let cli = Cli::try_parse_from(["meada", "run", "--folder", "/tmp/data"]).unwrap();
        let crate::cli::Commands::Run(args) = cli.command else {
            panic!("expected run command");
        };
        assert!(args.http.enabled());
        assert!(!args.http.no_serve_ui);
        assert_eq!(args.http.port, 8787);
    }

    #[test]
    fn no_serve_ui_disables_http() {
        let cli = Cli::try_parse_from(["meada", "run", "--folder", "/tmp/data", "--no-serve-ui"])
            .unwrap();
        let crate::cli::Commands::Run(args) = cli.command else {
            panic!("expected run command");
        };
        assert!(!args.http.enabled());
    }

    #[test]
    fn custom_http_port_parses() {
        let cli = Cli::try_parse_from(["meada", "run", "--folder", "/tmp/data", "--port", "9000"])
            .unwrap();
        let crate::cli::Commands::Run(args) = cli.command else {
            panic!("expected run command");
        };
        assert_eq!(args.http.port, 9000);
    }
}
