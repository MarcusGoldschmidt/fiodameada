surrealkit::embed_schema!();

mod case_validate;
mod config;
mod connect;
mod query;
mod quiet_stdout;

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
pub mod loader_paginations;
pub mod loader_runs;
pub mod search;
pub mod session_events;
pub mod sources;
pub mod graph_communities;
pub mod retrieve;

pub use config::DbConfig;
pub use connect::connect;

pub type DB = surrealdb::Surreal<surrealdb::engine::any::Any>;
