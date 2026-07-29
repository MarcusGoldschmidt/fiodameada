use std::path::{Path, PathBuf};

use meada_core::DatabaseConfig;

#[derive(Debug, Clone)]
pub enum DbBackend {
    Memory,
    Filesystem(PathBuf),
    Remote {
        url: String,
        username: Option<String>,
        password: Option<String>,
    },
}

#[derive(Debug, Clone)]
pub struct DbConfig {
    pub backend: DbBackend,
    pub namespace: String,
    pub database: String,
    /// Suppress schema sync progress on stdout (for machine-readable CLI output).
    pub quiet_sync: bool,
}

impl Default for DbConfig {
    fn default() -> Self {
        Self {
            backend: DbBackend::Memory,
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
            backend: DbBackend::Filesystem(path.into()),
            ..Self::default()
        }
    }

    pub fn remote(
        url: impl Into<String>,
        username: Option<String>,
        password: Option<String>,
    ) -> Self {
        Self {
            backend: DbBackend::Remote {
                url: url.into(),
                username,
                password,
            },
            ..Self::default()
        }
    }

    pub fn quiet_sync(mut self) -> Self {
        self.quiet_sync = true;
        self
    }

    pub fn is_local(&self) -> bool {
        !matches!(self.backend, DbBackend::Remote { .. })
    }
}

pub fn db_config_from_database(
    database: &DatabaseConfig,
    data_dir: &Path,
) -> DbConfig {
    match database {
        DatabaseConfig::Local {
            namespace,
            database: db_name,
            ..
        } => DbConfig {
            backend: DbBackend::Filesystem(data_dir.join("db")),
            namespace: namespace.clone(),
            database: db_name.clone(),
            quiet_sync: false,
        },
        DatabaseConfig::Remote {
            url,
            namespace,
            database: db_name,
            ..
        } => {
            let (username, password) = database.remote_credentials().unzip();
            DbConfig {
                backend: DbBackend::Remote {
                    url: url.clone(),
                    username,
                    password,
                },
                namespace: namespace.clone(),
                database: db_name.clone(),
                quiet_sync: false,
            }
        }
    }
}
