use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct DbConfig {
    /// Caminho do banco em disco (SurrealKV). `None` usa o engine em memória.
    pub path: Option<PathBuf>,
    pub namespace: String,
    pub database: String,
    /// Suppress schema sync progress on stdout (for machine-readable CLI output).
    pub quiet_sync: bool,
}

impl Default for DbConfig {
    fn default() -> Self {
        Self {
            path: None,
            namespace: "meada".to_string(),
            database: "main".to_string(),
            quiet_sync: false,
        }
    }
}

impl DbConfig {
    pub fn memory() -> Self {
        Self::default()
    }

    pub fn filesystem(path: impl Into<PathBuf>) -> Self {
        Self {
            path: Some(path.into()),
            ..Self::default()
        }
    }

    pub fn quiet_sync(mut self) -> Self {
        self.quiet_sync = true;
        self
    }
}
