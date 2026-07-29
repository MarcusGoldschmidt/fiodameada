use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};

fn default_namespace() -> String {
    "meada".to_string()
}

fn default_database() -> String {
    "main".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum DatabaseConfig {
    Local {
        #[serde(default)]
        data_dir: Option<PathBuf>,
        #[serde(default = "default_namespace")]
        namespace: String,
        #[serde(default = "default_database")]
        database: String,
    },
    Remote {
        url: String,
        #[serde(default)]
        username: Option<String>,
        #[serde(default)]
        password: Option<String>,
        #[serde(default)]
        data_dir: Option<PathBuf>,
        #[serde(default = "default_namespace")]
        namespace: String,
        #[serde(default = "default_database")]
        database: String,
    },
}

impl DatabaseConfig {
    pub fn validate(&self) -> anyhow::Result<()> {
        match self {
            DatabaseConfig::Local { namespace, database, .. } => {
                validate_ns_db(namespace, database)?;
            }
            DatabaseConfig::Remote {
                url,
                namespace,
                database,
                ..
            } => {
                if url.trim().is_empty() {
                    bail!("database.url must not be empty");
                }
                validate_ns_db(namespace, database)?;
            }
        }
        Ok(())
    }

    pub fn is_local(&self) -> bool {
        matches!(self, DatabaseConfig::Local { .. })
    }

    /// Returns YAML `data_dir` when set; otherwise `cli_fallback`.
    pub fn effective_data_dir(&self, cli_fallback: &Path) -> PathBuf {
        match self {
            DatabaseConfig::Local { data_dir, .. } => data_dir
                .clone()
                .unwrap_or_else(|| cli_fallback.to_path_buf()),
            DatabaseConfig::Remote { data_dir, .. } => data_dir
                .clone()
                .unwrap_or_else(|| cli_fallback.to_path_buf()),
        }
    }

    pub fn resolve_paths(&mut self, config_path: &Path) -> anyhow::Result<()> {
        let base_dir = config_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));

        match self {
            DatabaseConfig::Local { data_dir, .. } => {
                if let Some(path) = data_dir {
                    resolve_relative_path(path, base_dir)?;
                }
            }
            DatabaseConfig::Remote { data_dir, .. } => {
                if let Some(path) = data_dir {
                    resolve_relative_path(path, base_dir)?;
                }
            }
        }

        Ok(())
    }

    pub fn remote_credentials(&self) -> Option<(String, String)> {
        let DatabaseConfig::Remote {
            username,
            password,
            ..
        } = self
        else {
            return None;
        };

        let username = username
            .clone()
            .or_else(|| std::env::var("SURREALDB_USER").ok())?;
        let password = password
            .clone()
            .or_else(|| std::env::var("SURREALDB_PASS").ok())?;
        Some((username, password))
    }
}

fn validate_ns_db(namespace: &str, database: &str) -> anyhow::Result<()> {
    if namespace.trim().is_empty() {
        bail!("database.namespace must not be empty");
    }
    if database.trim().is_empty() {
        bail!("database.database must not be empty");
    }
    Ok(())
}

fn resolve_relative_path(path: &mut PathBuf, base_dir: &Path) -> anyhow::Result<()> {
    if path.is_relative() {
        *path = base_dir.join(&*path);
    }
    if path.exists() {
        *path = path
            .canonicalize()
            .with_context(|| format!("failed to resolve database path: {}", path.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_local_defaults() {
        let yaml = r#"
kind: local
"#;
        let config: DatabaseConfig = serde_yaml::from_str(yaml).unwrap();
        assert!(matches!(
            config,
            DatabaseConfig::Local {
                data_dir: None,
                namespace,
                database,
            } if namespace == "meada" && database == "main"
        ));
    }

    #[test]
    fn parse_remote_with_url() {
        let yaml = r#"
kind: remote
url: ws://localhost:8000
data_dir: ./data
"#;
        let config: DatabaseConfig = serde_yaml::from_str(yaml).unwrap();
        assert!(matches!(
            config,
            DatabaseConfig::Remote {
                url,
                data_dir: Some(_),
                ..
            } if url == "ws://localhost:8000"
        ));
    }

    #[test]
    fn effective_data_dir_uses_yaml_when_set() {
        let config: DatabaseConfig = serde_yaml::from_str(
            r#"
kind: local
data_dir: /var/meada
"#,
        )
        .unwrap();
        assert_eq!(
            config.effective_data_dir(Path::new("/cli/fallback")),
            PathBuf::from("/var/meada")
        );
    }

    #[test]
    fn effective_data_dir_falls_back_to_cli() {
        let config: DatabaseConfig = serde_yaml::from_str("kind: local").unwrap();
        assert_eq!(
            config.effective_data_dir(Path::new("/cli/fallback")),
            PathBuf::from("/cli/fallback")
        );
    }

    #[test]
    fn empty_remote_url_fails_validation() {
        let config: DatabaseConfig = serde_yaml::from_str(
            r#"
kind: remote
url: "  "
"#,
        )
        .unwrap();
        assert!(config.validate().is_err());
    }
}
