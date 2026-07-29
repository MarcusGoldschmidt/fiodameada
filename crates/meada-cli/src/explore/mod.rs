mod table;
mod tui;

use std::path::PathBuf;
use std::sync::Arc;
use std::io::IsTerminal;

use anyhow::bail;
use clap::{Parser, Subcommand};
use meada_api::{
    connect_db_config, get_artifact, get_evidence_detail, get_job_detail, list_artifacts, list_cases,
    list_evidences, list_jobs, list_sources, parse_job_status, print_json, DEFAULT_DATA_DIR,
};

use crate::http::{self, HttpServeArgs};
use crate::runtime_config::resolve_runtime_config;
use crate::util::{should_emit_json, should_use_tui};

#[derive(Parser)]
pub struct ExploreArgs {
    /// Directory with persisted `db/` and `blobs/` from `meada run` (default: `fiodameada-db`)
    #[arg(long, default_value = DEFAULT_DATA_DIR)]
    pub data_dir: PathBuf,

    /// YAML file with optional `database:` section (overrides `--data-dir` when set)
    #[arg(long)]
    pub config: Option<PathBuf>,

    /// Disable interactive browser
    #[arg(long)]
    pub no_tui: bool,

    #[command(flatten)]
    pub http: HttpServeArgs,

    #[command(subcommand)]
    pub command: Option<ExploreCommands>,
}

#[derive(Subcommand)]
pub enum ExploreCommands {
    /// List cases
    Cases {
        #[arg(long)]
        json: bool,
    },
    /// List sources
    Sources {
        #[arg(long)]
        case: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// List evidences
    Evidences {
        #[arg(long)]
        case: Option<String>,
        #[arg(long)]
        source: Option<String>,
        #[arg(long)]
        parent: Option<String>,
        #[arg(long)]
        root: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Show evidence detail
    Evidence {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// List jobs
    Jobs {
        #[arg(long)]
        case: String,
        #[arg(long)]
        topic: Option<String>,
        #[arg(long)]
        status: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Show job detail with events
    Job {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// List artifacts
    Artifacts {
        #[arg(long)]
        case: Option<String>,
        #[arg(long)]
        evidence: Option<String>,
        #[arg(long)]
        root: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Show artifact detail
    Artifact {
        id: String,
        #[arg(long)]
        json: bool,
    },
}

pub async fn explore(args: ExploreArgs) -> anyhow::Result<()> {
    let runtime = resolve_runtime_config(args.data_dir.clone(), args.config.as_deref()).await?;
    let db = Arc::new(connect_db_config(&runtime.db).await?);
    let server = args.http.start(db.clone(), &runtime.data_dir).await?;
    let had_subcommand = args.command.is_some();

    let result = match args.command {
        None => run_browser(&args, &db).await,
        Some(ExploreCommands::Cases { json }) => cases_handler(&db, json).await,
        Some(ExploreCommands::Sources { case, json }) => {
            sources_handler(&db, case.as_deref(), json).await
        }
        Some(ExploreCommands::Evidences {
            case,
            source,
            parent,
            root,
            json,
        }) => {
            evidences_handler(
                &db,
                case.as_deref(),
                source.as_deref(),
                parent.as_deref(),
                root.as_deref(),
                json,
            )
            .await
        }
        Some(ExploreCommands::Evidence { id, json }) => evidence_handler(&db, &id, json).await,
        Some(ExploreCommands::Jobs {
            case,
            topic,
            status,
            json,
        }) => jobs_handler(&db, &case, topic.as_deref(), status.as_deref(), json).await,
        Some(ExploreCommands::Job { id, json }) => job_handler(&db, &id, json).await,
        Some(ExploreCommands::Artifacts {
            case,
            evidence,
            root,
            json,
        }) => artifacts_handler(
            &db,
            case.as_deref(),
            evidence.as_deref(),
            root.as_deref(),
            json,
        )
        .await,
        Some(ExploreCommands::Artifact { id, json }) => artifact_handler(&db, &id, json).await,
    };

    if server.is_some() && had_subcommand && std::io::stdout().is_terminal() {
        eprintln!("press Ctrl+C to stop web UI");
        http::wait_for_shutdown().await?;
    }

    HttpServeArgs::shutdown(server).await;
    result
}

async fn run_browser(args: &ExploreArgs, db: &meada::DB) -> anyhow::Result<()> {
    if should_use_tui(args.no_tui) {
        return tui::run_browser(db).await;
    }

    if args.http.enabled() {
        eprintln!("press Ctrl+C to stop web UI");
        http::wait_for_shutdown().await?;
        return Ok(());
    }

    bail!(
        "interactive browser requires a TTY; pass a subcommand (e.g. `cases --json`), use `--no-serve-ui`, or omit --no-tui"
    );
}

async fn cases_handler(db: &meada::DB, explicit_json: bool) -> anyhow::Result<()> {
    if should_emit_json(explicit_json) {
        print_json(&list_cases(db).await?)
    } else {
        table::print_cases(&meada::db::cases::list_cases(db).await?);
        Ok(())
    }
}

async fn sources_handler(
    db: &meada::DB,
    case: Option<&str>,
    explicit_json: bool,
) -> anyhow::Result<()> {
    if should_emit_json(explicit_json) {
        print_json(&list_sources(db, case).await?)
    } else {
        let sources = match case {
            Some(case_id) => {
                let case_id = meada_worker::parse_record_id(case_id)?;
                meada::db::sources::list_sources_by_case(db, &case_id).await?
            }
            None => meada::db::sources::list_sources(db).await?,
        };
        table::print_sources(&sources);
        Ok(())
    }
}

async fn evidences_handler(
    db: &meada::DB,
    case: Option<&str>,
    source: Option<&str>,
    parent: Option<&str>,
    root: Option<&str>,
    explicit_json: bool,
) -> anyhow::Result<()> {
    if should_emit_json(explicit_json) {
        print_json(&list_evidences(db, case, source, parent, root, false, None, None).await?)
    } else {
        let evidences = if let Some(root_id) = root {
            let root_id = meada_worker::parse_record_id(root_id)?;
            meada::db::evidences::list_evidences_by_root(db, &root_id).await?
        } else if let Some(parent_id) = parent {
            let parent_id = meada_worker::parse_record_id(parent_id)?;
            meada::db::evidences::list_evidences_by_parent(db, &parent_id).await?
        } else if let Some(source_id) = source {
            let source_id = meada_worker::parse_record_id(source_id)?;
            meada::db::evidences::list_evidences_by_source(db, &source_id).await?
        } else if let Some(case_id) = case {
            let case_id = meada_worker::parse_record_id(case_id)?;
            meada::db::evidences::list_evidences_by_case(db, &case_id).await?
        } else {
            bail!("evidences requires --case, --source, --parent, or --root");
        };
        table::print_evidences(&evidences);
        Ok(())
    }
}

async fn evidence_handler(db: &meada::DB, id: &str, explicit_json: bool) -> anyhow::Result<()> {
    let detail = get_evidence_detail(db, id).await?;

    if should_emit_json(explicit_json) {
        print_json(&detail)
    } else {
        table::print_evidence_detail(&detail);
        Ok(())
    }
}

async fn jobs_handler(
    db: &meada::DB,
    case: &str,
    topic: Option<&str>,
    status: Option<&str>,
    explicit_json: bool,
) -> anyhow::Result<()> {
    if should_emit_json(explicit_json) {
        print_json(&list_jobs(db, case, topic, status).await?)
    } else {
        let case_id = meada_worker::parse_record_id(case)?;
        let status = match status {
            Some(value) => Some(parse_job_status(value)?),
            None => None,
        };
        let jobs = meada::db::jobs::list_jobs_by_case(
            db,
            meada::db::jobs::ListJobsFilter {
                case_id: &case_id,
                topic,
                status,
                limit: None,
            },
        )
        .await?;
        table::print_jobs(&jobs);
        Ok(())
    }
}

async fn job_handler(db: &meada::DB, id: &str, explicit_json: bool) -> anyhow::Result<()> {
    let detail = get_job_detail(db, id).await?;

    if should_emit_json(explicit_json) {
        print_json(&detail)
    } else {
        table::print_job_detail(&detail);
        Ok(())
    }
}

async fn artifacts_handler(
    db: &meada::DB,
    case: Option<&str>,
    evidence: Option<&str>,
    root: Option<&str>,
    explicit_json: bool,
) -> anyhow::Result<()> {
    if should_emit_json(explicit_json) {
        print_json(&list_artifacts(db, case, evidence, root).await?)
    } else {
        let artifacts = if let Some(root_id) = root {
            let root_id = meada_worker::parse_record_id(root_id)?;
            meada::db::artifacts::list_artifacts_by_root_evidence(db, &root_id).await?
        } else if let Some(evidence_id) = evidence {
            let evidence_id = meada_worker::parse_record_id(evidence_id)?;
            meada::db::artifacts::list_artifacts_by_evidence(db, &evidence_id).await?
        } else if let Some(case_id) = case {
            let case_id = meada_worker::parse_record_id(case_id)?;
            meada::db::artifacts::list_artifacts_by_case(db, &case_id).await?
        } else {
            bail!("artifacts requires --case, --evidence, or --root");
        };
        table::print_artifacts(&artifacts);
        Ok(())
    }
}

async fn artifact_handler(db: &meada::DB, id: &str, explicit_json: bool) -> anyhow::Result<()> {
    let view = get_artifact(db, id).await?;

    if should_emit_json(explicit_json) {
        print_json(&view)
    } else {
        table::print_artifact_detail(&view);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::{CommandFactory, Parser};

    use crate::cli::{Cli, Commands};

    #[test]
    fn explore_help_works() {
        ExploreArgs::command().debug_assert();
    }

    #[test]
    fn http_serve_enabled_by_default() {
        let cli =
            Cli::try_parse_from(["meada", "explore", "--data-dir", "fiodameada-db"]).unwrap();
        let Commands::Explore(args) = cli.command else {
            panic!("expected explore command");
        };
        assert!(args.http.enabled());
    }

    #[test]
    fn no_serve_ui_disables_http() {
        let cli = Cli::try_parse_from([
            "meada",
            "explore",
            "--data-dir",
            "fiodameada-db",
            "--no-serve-ui",
        ])
        .unwrap();
        let Commands::Explore(args) = cli.command else {
            panic!("expected explore command");
        };
        assert!(!args.http.enabled());
    }
}
