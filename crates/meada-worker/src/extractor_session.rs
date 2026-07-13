use std::path::PathBuf;

use bytes::Bytes;
use chrono::Utc;
use meada_core::{SessionEventCollector, SessionEventLevel, SessionEventsConfig};
use meada_extractor::{
    Artifact, ArtifactContent, ArtifactSpec, DerivedEvidence, DerivedEvidenceContent,
    DerivedEvidenceSpec, EvidenceInput, ExtractResult, ExtractorSession, Pagination,
    RetryableReason, derived_evidence_properties,
};
use tempfile::TempDir;
use tokio::io::AsyncReadExt;

pub struct FsExtractorSession {
    _temp_dir: TempDir,
    temp_root: PathBuf,
    current: Pagination,
    evidence: EvidenceInput,
    inline_threshold: u64,
    pages: Vec<Pagination>,
    artifacts: Vec<Artifact>,
    evidences: Vec<DerivedEvidence>,
    temp_counter: u64,
    events: SessionEventCollector,
}

impl FsExtractorSession {
    pub fn new(
        current: Pagination,
        evidence: EvidenceInput,
        inline_threshold: u64,
        events_config: SessionEventsConfig,
    ) -> anyhow::Result<Self> {
        let temp_dir = TempDir::new()?;
        let temp_root = temp_dir.path().to_path_buf();

        Ok(Self {
            _temp_dir: temp_dir,
            temp_root,
            current,
            evidence,
            inline_threshold,
            pages: Vec::new(),
            artifacts: Vec::new(),
            evidences: Vec::new(),
            temp_counter: 0,
            events: SessionEventCollector::new(events_config),
        })
    }

    fn next_temp_path(&mut self, file_name: &str) -> PathBuf {
        let path = self
            .temp_root
            .join(format!("{}_{file_name}", self.temp_counter));
        self.temp_counter += 1;
        path
    }

    fn push_artifact(
        &mut self,
        spec: ArtifactSpec,
        size: u64,
        content: ArtifactContent,
    ) -> Artifact {
        let artifact_key = spec.artifact_key();
        let artifact = Artifact {
            id: spec.id,
            artifact_key,
            artifact_group: spec.artifact_group,
            value: spec.value,
            content_type: spec.content_type,
            size,
            content,
            created_at: Utc::now(),
        };
        self.artifacts.push(artifact.clone());
        artifact
    }

    fn derived_source_key(&self, id: &str) -> String {
        format!("{}::{}", self.evidence.source_key, id)
    }

    fn push_evidence(
        &mut self,
        spec: DerivedEvidenceSpec,
        size: u64,
        content: DerivedEvidenceContent,
    ) -> DerivedEvidence {
        let source_key = self.derived_source_key(&spec.id);
        let properties = derived_evidence_properties(&spec);
        let evidence = DerivedEvidence {
            id: spec.id,
            source_key,
            content_type: spec.content_type,
            size,
            content,
            properties,
            collected_at: Utc::now(),
        };
        self.evidences.push(evidence.clone());
        evidence
    }
}

#[async_trait::async_trait]
impl ExtractorSession for FsExtractorSession {
    fn current_pagination(&self) -> &Pagination {
        &self.current
    }

    fn current_evidence(&self) -> &EvidenceInput {
        &self.evidence
    }

    fn add_page(&mut self, pagination: Pagination) {
        self.pages.push(pagination);
    }

    async fn add_artifact(
        &mut self,
        spec: ArtifactSpec,
        data: Bytes,
    ) -> Result<Artifact, RetryableReason> {
        let size = data.len() as u64;
        let content = if size <= self.inline_threshold {
            ArtifactContent::Inline { data }
        } else {
            let path = self.next_temp_path(&format!("{}.bin", spec.id));
            tokio::fs::write(&path, &data)
                .await
                .map_err(|e| RetryableReason::TempIo {
                    message: e.to_string(),
                })?;
            ArtifactContent::StoredTemp {
                path: path.to_string_lossy().into_owned(),
            }
        };
        Ok(self.push_artifact(spec, size, content))
    }

    async fn add_artifact_from_reader(
        &mut self,
        spec: ArtifactSpec,
        file_name: &str,
        reader: &mut (dyn tokio::io::AsyncRead + Send + Unpin),
    ) -> Result<Artifact, RetryableReason> {
        let mut buf = Vec::new();
        reader
            .read_to_end(&mut buf)
            .await
            .map_err(|e| RetryableReason::TempIo {
                message: e.to_string(),
            })?;
        let size = buf.len() as u64;
        let path = self.next_temp_path(file_name);
        tokio::fs::write(&path, &buf)
            .await
            .map_err(|e| RetryableReason::TempIo {
                message: e.to_string(),
            })?;
        Ok(self.push_artifact(
            spec,
            size,
            ArtifactContent::StoredTemp {
                path: path.to_string_lossy().into_owned(),
            },
        ))
    }

    async fn add_artifact_value(
        &mut self,
        spec: ArtifactSpec,
    ) -> Result<Artifact, RetryableReason> {
        let size = serde_json::to_string(&spec.value)
            .map(|s| s.len() as u64)
            .unwrap_or(0);
        Ok(self.push_artifact(spec, size, ArtifactContent::Json))
    }

    async fn add_evidence(
        &mut self,
        spec: DerivedEvidenceSpec,
        data: Bytes,
    ) -> Result<DerivedEvidence, RetryableReason> {
        let size = data.len() as u64;
        let content = if size <= self.inline_threshold {
            DerivedEvidenceContent::Inline { data }
        } else {
            let path = self.next_temp_path(&format!("{}.bin", spec.id));
            tokio::fs::write(&path, &data)
                .await
                .map_err(|e| RetryableReason::TempIo {
                    message: e.to_string(),
                })?;
            DerivedEvidenceContent::StoredTemp {
                path: path.to_string_lossy().into_owned(),
            }
        };
        Ok(self.push_evidence(spec, size, content))
    }

    async fn add_evidence_from_reader(
        &mut self,
        spec: DerivedEvidenceSpec,
        file_name: &str,
        reader: &mut (dyn tokio::io::AsyncRead + Send + Unpin),
    ) -> Result<DerivedEvidence, RetryableReason> {
        let mut buf = Vec::new();
        reader
            .read_to_end(&mut buf)
            .await
            .map_err(|e| RetryableReason::TempIo {
                message: e.to_string(),
            })?;
        let size = buf.len() as u64;
        let path = self.next_temp_path(file_name);
        tokio::fs::write(&path, &buf)
            .await
            .map_err(|e| RetryableReason::TempIo {
                message: e.to_string(),
            })?;
        Ok(self.push_evidence(
            spec,
            size,
            DerivedEvidenceContent::StoredTemp {
                path: path.to_string_lossy().into_owned(),
            },
        ))
    }

    fn into_result(self) -> ExtractResult {
        ExtractResult {
            pages: self.pages,
            artifacts: self.artifacts,
            evidences: self.evidences,
            events: self.events.take_events(),
        }
    }

    fn event(
        &mut self,
        level: SessionEventLevel,
        message: &str,
        properties: serde_json::Value,
    ) {
        self.events.record(level, message, properties);
    }
}
