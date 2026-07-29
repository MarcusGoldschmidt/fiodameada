surrealkit::embed_schema!();

mod case_validate;
mod config;
mod connect;
mod query;
mod quiet_stdout;
mod root_evidence_backfill;

pub mod artifacts;
pub mod chat_messages;
pub mod chunks;
pub mod cases;
pub mod entities;
pub mod evidence_convert;
pub mod evidences;
pub mod extractor_runs;
pub mod job_events;
pub mod jobs;
pub mod llm_calls;
pub mod loader_paginations;
pub mod loader_runs;
pub mod search;
pub mod session_events;
pub mod sources;
pub mod graph_communities;
pub mod retrieve;

pub use config::{DbBackend, DbConfig, db_config_from_database};
pub use connect::connect;

pub type DB = surrealdb::Surreal<surrealdb::engine::any::Any>;
