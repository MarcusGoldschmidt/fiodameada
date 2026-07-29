use std::collections::HashSet;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use meada::core::{CreateCaseInput, CreateSourceInput, DatabaseConfig, ExtractorsConfig, RagConfig, SourceConfig};
use serde::Deserialize;
use surrealdb::types::RecordId;
use tokio::fs;

#[derive(Debug, Deserialize)]
pub struct CaseFile {
    #[serde(default)]
    pub database: Option<DatabaseConfig>,
    pub case: CaseSpec,
    pub sources: Vec<SourceEntry>,
    #[serde(default)]
    pub extractors: Option<ExtractorsConfig>,
    #[serde(default)]
    pub rag: Option<RagConfig>,
}

#[derive(Debug, Deserialize)]
pub struct CaseSpec {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub metadata: serde_json::Value,
}

#[derive(Debug, Deserialize)]
pub struct SourceEntry {
    pub name: String,
    #[serde(flatten)]
    pub spec: SourceSpec,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub schedule: Option<String>,
}

fn default_enabled() -> bool {
    true
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SourceSpec {
    Folder {
        path: PathBuf,
        #[serde(default)]
        copy_blobs: bool,
    },
    Runtime {
        script: PathBuf,
        #[serde(default)]
        params_file: Option<PathBuf>,
        #[serde(default)]
        params: serde_json::Value,
    },
}

impl CaseFile {
    pub async fn load(path: &Path) -> anyhow::Result<Self> {
        let contents = fs::read_to_string(path)
            .await
            .with_context(|| format!("failed to read config file: {}", path.display()))?;

        let mut case_file: CaseFile = serde_yaml::from_str(&contents)
            .with_context(|| format!("failed to parse YAML config: {}", path.display()))?;

        case_file.validate()?;
        case_file.resolve_database_paths(path)?;
        case_file.resolve_paths(path)?;
        case_file.resolve_extractor_paths(path)?;
        case_file.validate_source_paths().await?;

        Ok(case_file)
    }

    async fn validate_source_paths(&self) -> anyhow::Result<()> {
        for source in &self.sources {
            match &source.spec {
                SourceSpec::Folder { path, .. } => {
                    let metadata = fs::metadata(path)
                        .await
                        .with_context(|| {
                            format!(
                                "source {} folder not found: {}",
                                source.name,
                                path.display()
                            )
                        })?;

                    if !metadata.is_dir() {
                        bail!(
                            "source {} path must be a directory: {}",
                            source.name,
                            path.display()
                        );
                    }
                }
                SourceSpec::Runtime {
                    script,
                    params_file,
                    ..
                } => {
                    let script_meta = fs::metadata(script)
                        .await
                        .with_context(|| {
                            format!(
                                "source {} script not found: {}",
                                source.name,
                                script.display()
                            )
                        })?;

                    if !script_meta.is_file() {
                        bail!(
                            "source {} script must be a file: {}",
                            source.name,
                            script.display()
                        );
                    }

                    if let Some(params_file) = params_file {
                        let params_meta = fs::metadata(params_file)
                            .await
                            .with_context(|| {
                                format!(
                                    "source {} params_file not found: {}",
                                    source.name,
                                    params_file.display()
                                )
                            })?;

                        if !params_meta.is_file() {
                            bail!(
                                "source {} params_file must be a file: {}",
                                source.name,
                                params_file.display()
                            );
                        }
                    }
                }
            }
        }

        Ok(())
    }

    fn validate(&self) -> anyhow::Result<()> {
        if let Some(database) = &self.database {
            database.validate()?;
        }

        if self.case.name.trim().is_empty() {
            bail!("case.name must not be empty");
        }

        if self.sources.is_empty() {
            bail!("sources must contain at least one entry");
        }

        let mut names = HashSet::new();
        for source in &self.sources {
            if source.name.trim().is_empty() {
                bail!("source name must not be empty");
            }
            if !names.insert(&source.name) {
                bail!("duplicate source name: {}", source.name);
            }
        }

        Ok(())
    }

    fn resolve_database_paths(&mut self, config_path: &Path) -> anyhow::Result<()> {
        if let Some(database) = self.database.as_mut() {
            database.resolve_paths(config_path)?;
        }
        Ok(())
    }

    fn resolve_paths(&mut self, config_path: &Path) -> anyhow::Result<()> {
        let base_dir = config_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));

        for source in &mut self.sources {
            match &mut source.spec {
                SourceSpec::Folder { path, .. } => {
                    if path.is_relative() {
                        *path = base_dir.join(&*path);
                    }
                    *path = path.canonicalize().with_context(|| {
                        format!(
                            "failed to resolve source path for {}: {}",
                            source.name,
                            path.display()
                        )
                    })?;
                }
                SourceSpec::Runtime {
                    script,
                    params_file,
                    ..
                } => {
                    if script.is_relative() {
                        *script = base_dir.join(&*script);
                    }
                    *script = script.canonicalize().with_context(|| {
                        format!(
                            "failed to resolve script path for {}: {}",
                            source.name,
                            script.display()
                        )
                    })?;

                    if let Some(params_file) = params_file {
                        if params_file.is_relative() {
                            *params_file = base_dir.join(&*params_file);
                        }
                        *params_file = params_file.canonicalize().with_context(|| {
                            format!(
                                "failed to resolve params_file for {}: {}",
                                source.name,
                                params_file.display()
                            )
                        })?;
                    }
                }
            }
        }

        Ok(())
    }

    fn resolve_extractor_paths(&mut self, config_path: &Path) -> anyhow::Result<()> {
        let Some(extractors) = self.extractors.as_mut() else {
            return Ok(());
        };

        let base_dir = config_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));

        for group in &mut extractors.regex.custom_groups {
            if let Some(script) = group.post_process.as_mut() {
                if script.is_relative() {
                    *script = base_dir.join(&*script);
                }
                *script = script.canonicalize().with_context(|| {
                    format!(
                        "failed to resolve regex post_process script: {}",
                        script.display()
                    )
                })?;
            }
        }

        Ok(())
    }

    pub fn case_input(&self) -> CreateCaseInput {
        let mut metadata = if self.case.metadata.is_null() {
            serde_json::json!({})
        } else {
            self.case.metadata.clone()
        };

        if let Some(extractors) = &self.extractors {
            if let serde_json::Value::Object(ref mut map) = metadata {
                map.insert(
                    "extractors".to_string(),
                    serde_json::to_value(extractors).expect("extractors config serializes"),
                );
            }
        }

        if let Some(rag) = &self.rag {
            if let serde_json::Value::Object(ref mut map) = metadata {
                map.insert(
                    "rag".to_string(),
                    serde_json::to_value(rag).expect("rag config serializes"),
                );
            }
        }

        CreateCaseInput {
            name: self.case.name.clone(),
            description: self.case.description.clone(),
            metadata,
        }
    }

    pub fn source_input(&self, entry: &SourceEntry, case_id: &RecordId) -> CreateSourceInput {
        CreateSourceInput {
            case_id: case_id.clone(),
            name: entry.name.clone(),
            config: entry.spec.to_source_config(),
            enabled: entry.enabled,
            schedule: entry.schedule.clone(),
        }
    }
}

impl SourceSpec {
    pub fn to_source_config(&self) -> SourceConfig {
        match self {
            SourceSpec::Folder { path, copy_blobs } => SourceConfig::Folder {
                path: path.to_string_lossy().into_owned(),
                copy_blobs: *copy_blobs,
            },
            SourceSpec::Runtime {
                script,
                params_file,
                params,
            } => SourceConfig::Runtime {
                script: script.to_string_lossy().into_owned(),
                params_file: params_file
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned()),
                params: if params.is_null() {
                    serde_json::json!({})
                } else {
                    params.clone()
                },
            },
        }
    }

    pub fn label(&self) -> String {
        match self {
            SourceSpec::Folder { path, .. } => path.to_string_lossy().into_owned(),
            SourceSpec::Runtime { script, .. } => script.to_string_lossy().into_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
use super::*;
use std::path::PathBuf;

    #[test]
    fn parse_valid_yaml() {
        let yaml = r#"
case:
  name: test-case
  description: A test case
  metadata:
    priority: high
sources:
  - name: main
    kind: folder
    path: /tmp/data
    copy_blobs: true
    enabled: true
  - name: disabled
    kind: folder
    path: /tmp/other
    enabled: false
"#;
        let case_file: CaseFile = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(case_file.case.name, "test-case");
        assert_eq!(case_file.sources.len(), 2);
        assert!(case_file.sources[0].enabled);
        assert!(!case_file.sources[1].enabled);
    }

    #[test]
    fn parse_extractors_section_into_case_metadata() {
        let yaml = r#"
case:
  name: test
extractors:
  metadata:
    enabled: false
  pdf:
    extract_images: false
  regex:
    disabled_groups: [bitcoin]
sources:
  - name: main
    kind: folder
    path: /tmp/data
"#;
        let case_file: CaseFile = serde_yaml::from_str(yaml).unwrap();
        let input = case_file.case_input();
        assert_eq!(input.metadata["extractors"]["metadata"]["enabled"], false);
        assert_eq!(input.metadata["extractors"]["pdf"]["extract_images"], false);
        assert_eq!(input.metadata["extractors"]["regex"]["disabled_groups"][0], "bitcoin");
    }

    #[test]
    fn parse_database_local_section() {
        let yaml = r#"
database:
  kind: local
  data_dir: ./fiodameada-db
case:
  name: test
sources:
  - name: main
    kind: folder
    path: /tmp/data
"#;
        let case_file: CaseFile = serde_yaml::from_str(yaml).unwrap();
        assert!(matches!(
            case_file.database,
            Some(DatabaseConfig::Local {
                data_dir: Some(path),
                ..
            }) if path == PathBuf::from("./fiodameada-db")
        ));
    }

    #[test]
    fn parse_database_remote_section() {
        let yaml = r#"
database:
  kind: remote
  url: ws://localhost:8000
  username: root
  password: meada
  data_dir: ./fiodameada-db
case:
  name: test
sources:
  - name: main
    kind: folder
    path: /tmp/data
"#;
        let case_file: CaseFile = serde_yaml::from_str(yaml).unwrap();
        assert!(matches!(
            case_file.database,
            Some(DatabaseConfig::Remote {
                url,
                username: Some(user),
                password: Some(pass),
                ..
            }) if url == "ws://localhost:8000" && user == "root" && pass == "meada"
        ));
    }

    #[test]
    fn invalid_kind_fails() {
        let yaml = r#"
case:
  name: test
sources:
  - name: x
    kind: http
    url: https://example.com
"#;
        let err = serde_yaml::from_str::<CaseFile>(yaml).unwrap_err();
        assert!(err.to_string().contains("unknown variant"));
    }

    #[test]
    fn duplicate_source_names_fail_validation() {
        let yaml = r#"
case:
  name: test
sources:
  - name: dup
    kind: folder
    path: /a
  - name: dup
    kind: folder
    path: /b
"#;
        let case_file: CaseFile = serde_yaml::from_str(yaml).unwrap();
        let err = case_file.validate().unwrap_err();
        assert!(err.to_string().contains("duplicate source name"));
    }

    #[tokio::test]
    async fn resolve_relative_paths_from_config_dir() {
        let dir = tempfile::tempdir().unwrap();
        let data_dir = dir.path().join("data");
        fs::create_dir_all(&data_dir).await.unwrap();

        let config_path = dir.path().join("case.yaml");
        let yaml = format!(
            r#"
case:
  name: test
sources:
  - name: main
    kind: folder
    path: ./data
"#
        );
        fs::write(&config_path, yaml).await.unwrap();

        let case_file = CaseFile::load(&config_path).await.unwrap();
        match &case_file.sources[0].spec {
            SourceSpec::Folder { path, .. } => {
                assert_eq!(path, &data_dir.canonicalize().unwrap());
            }
            SourceSpec::Runtime { .. } => panic!("expected folder source"),
        }
    }

    #[test]
    fn source_spec_converts_to_source_config() {
        let spec = SourceSpec::Folder {
            path: PathBuf::from("/data"),
            copy_blobs: true,
        };
        let config = spec.to_source_config();
        assert_eq!(
            config,
            SourceConfig::Folder {
                path: "/data".into(),
                copy_blobs: true,
            }
        );
    }

    #[tokio::test]
    async fn parse_runtime_source_with_params_file() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("loader.ts");
        let params_file = dir.path().join("params.json");
        fs::write(&script, "export default {}").await.unwrap();
        fs::write(&params_file, r#"{"plp_ids":["1"]}"#)
            .await
            .unwrap();

        let config_path = dir.path().join("case.yaml");
        let yaml = format!(
            r#"
case:
  name: runtime-case
sources:
  - name: web
    kind: runtime
    script: {}
    params_file: {}
"#,
            script.display(),
            params_file.display()
        );
        fs::write(&config_path, yaml).await.unwrap();

        let case_file = CaseFile::load(&config_path).await.unwrap();
        match &case_file.sources[0].spec {
            SourceSpec::Runtime {
                script: loaded_script,
                params_file: Some(loaded_params),
                params,
            } => {
                assert_eq!(loaded_script, &script.canonicalize().unwrap());
                assert_eq!(loaded_params, &params_file.canonicalize().unwrap());
                assert!(params.is_null());
            }
            _ => panic!("expected runtime source"),
        }
    }
}
