mod cli;
mod case_file;
mod config;
mod explore;
mod http;
mod run;
mod runtime_config;
mod signals;
mod sync;
mod tui;
mod util;

use clap::Parser;
use meada_telemetry;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _telemetry = meada_telemetry::init("meada-cli")?;

    let cli = cli::Cli::parse();

    match cli.command {
        cli::Commands::Run(args) => run::run(args).await,
        cli::Commands::Explore(args) => explore::explore(args).await,
    }
}
