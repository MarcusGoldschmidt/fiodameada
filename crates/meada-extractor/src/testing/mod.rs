use bytes::Bytes;
use chrono::Utc;
use meada_core::{SessionEventCollector, SessionEventLevel, SessionEventsConfig};
use tokio::io::AsyncReadExt;

use crate::artifact::{Artifact, ArtifactContent, ArtifactSpec};
use crate::derived_evidence::{
    DerivedEvidence, DerivedEvidenceContent, DerivedEvidenceSpec, derived_evidence_properties,
};
use crate::error::RetryableReason;
use crate::evidence::EvidenceInput;
use crate::pagination::Pagination;
use crate::result::ExtractResult;
use crate::session::ExtractorSession;

/// Implementação em memória de [`ExtractorSession`] para testes de extractors.
///
/// Simula a lógica inline vs temp do runtime: artefatos pequenos ficam inline,
/// grandes vão para arquivos temporários simulados em memória.
pub struct MockSession {
    current: Pagination,
    evidence: EvidenceInput,
    inline_threshold: u64,
    pages: Vec<Pagination>,
    artifacts: Vec<Artifact>,
    evidences: Vec<DerivedEvidence>,
    temp_files: Vec<(String, Bytes)>,
    events: SessionEventCollector,
}

impl MockSession {
    pub fn new(
        current: Pagination,
        evidence: EvidenceInput,
        inline_threshold: u64,
    ) -> Self {
        Self::with_events_config(
            current,
            evidence,
            inline_threshold,
            SessionEventsConfig::default(),
        )
    }

    pub fn with_events_config(
        current: Pagination,
        evidence: EvidenceInput,
        inline_threshold: u64,
        events_config: SessionEventsConfig,
    ) -> Self {
        Self {
            current,
            evidence,
            inline_threshold,
            pages: Vec::new(),
            artifacts: Vec::new(),
            evidences: Vec::new(),
            temp_files: Vec::new(),
            events: SessionEventCollector::new(events_config),
        }
    }

    pub fn temp_files(&self) -> &[(String, Bytes)] {
        &self.temp_files
    }

    pub fn artifacts(&self) -> &[Artifact] {
        &self.artifacts
    }

    pub fn pages(&self) -> &[Pagination] {
        &self.pages
    }

    pub fn evidences(&self) -> &[DerivedEvidence] {
        &self.evidences
    }

    pub fn events(&self) -> &[meada_core::SessionEvent] {
        self.events.events()
    }

    fn store_temp(&mut self, file_name: &str, data: Bytes) -> String {
        let path = format!("{}/{file_name}", self.temp_files.len());
        self.temp_files.push((path.clone(), data));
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
impl ExtractorSession for MockSession {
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
            let path = self.store_temp(&format!("{}.bin", spec.id), data);
            ArtifactContent::StoredTemp { path }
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
        let path = self.store_temp(file_name, Bytes::from(buf));
        Ok(self.push_artifact(
            spec,
            size,
            ArtifactContent::StoredTemp { path },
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
            let path = self.store_temp(&format!("{}.bin", spec.id), data);
            DerivedEvidenceContent::StoredTemp { path }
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
        let path = self.store_temp(file_name, Bytes::from(buf));
        Ok(self.push_evidence(
            spec,
            size,
            DerivedEvidenceContent::StoredTemp { path },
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
