use clap::Parser;

use crate::explore::ExploreArgs;
use crate::run::RunArgs;

#[derive(Parser)]
#[command(name = "meada", about = "Fio da Meada — evidence collection and analysis")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Parser)]
pub enum Commands {
    /// Run the loader pipeline on a folder
    Run(RunArgs),
    /// Browse persisted pipeline data
    Explore(ExploreArgs),
}
