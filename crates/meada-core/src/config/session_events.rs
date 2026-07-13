use serde::{Deserialize, Serialize};
use surrealdb::types::SurrealValue;

#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[surreal(untagged)]
pub enum SessionEventLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl SessionEventLevel {
    pub fn enabled_for(self, min_level: SessionEventLevel) -> bool {
        self >= min_level
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "trace" => Some(Self::Trace),
            "debug" => Some(Self::Debug),
            "info" => Some(Self::Info),
            "warn" => Some(Self::Warn),
            "error" => Some(Self::Error),
            _ => None,
        }
    }
}

#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[surreal(untagged)]
pub enum SessionEventMode {
    Off,
    Log,
    Store,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionEventsConfig {
    pub mode: SessionEventMode,
    pub min_level: SessionEventLevel,
}

impl Default for SessionEventsConfig {
    fn default() -> Self {
        Self {
            mode: SessionEventMode::Log,
            min_level: SessionEventLevel::Info,
        }
    }
}
