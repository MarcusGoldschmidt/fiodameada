use crate::artifact::{Artifact, ArtifactSpec};
use crate::derived_evidence::{DerivedEvidence, DerivedEvidenceSpec};
use crate::error::RetryableReason;
use crate::evidence::EvidenceInput;
use crate::pagination::{Pagination, PaginationKind};
use crate::result::ExtractResult;
use meada_core::SessionEventLevel;

/// Sessão de uma invocação de [`crate::Extractor::extract`].
///
/// Acumula artefatos, evidências derivadas e as próximas paginações descobertas
/// pelo extractor,
/// gerencia os arquivos temporários da sessão e decide se o conteúdo de cada
/// artefato fica inline (RAM) ou em arquivo temporário, com base no threshold
/// configurado na criação da sessão pelo runtime.
///
/// O extractor nunca monta [`crate::ArtifactContent`] nem [`ExtractResult`]
/// diretamente: ele só fornece [`ArtifactSpec`] e enfileira paginações.
#[async_trait::async_trait]
pub trait ExtractorSession: Send {
    /// Paginação atual sendo processada (input do extract).
    fn current_pagination(&self) -> &Pagination;

    /// Evidência sendo processada nesta sessão.
    fn current_evidence(&self) -> &EvidenceInput;

    /// Enfileira uma paginação para processamento futuro.
    fn add_page(&mut self, pagination: Pagination);

    /// Atalho: enfileira uma paginação filha da paginação atual.
    fn add_child_page(&mut self, key: &str, kind: PaginationKind) {
        let page = self.current_pagination().child(key, kind);
        self.add_page(page);
    }

    /// Adiciona um artefato a partir de bytes já em memória.
    ///
    /// A sessão decide: `Inline` se o tamanho couber no threshold,
    /// senão grava em arquivo temporário (`StoredTemp`).
    async fn add_artifact(
        &mut self,
        spec: ArtifactSpec,
        data: bytes::Bytes,
    ) -> Result<Artifact, RetryableReason>;

    /// Adiciona um artefato a partir de um stream — sempre grava em arquivo
    /// temporário (`StoredTemp`). Usar para conteúdo grande ou quando o
    /// tamanho é desconhecido upfront.
    async fn add_artifact_from_reader(
        &mut self,
        spec: ArtifactSpec,
        file_name: &str,
        reader: &mut (dyn tokio::io::AsyncRead + Send + Unpin),
    ) -> Result<Artifact, RetryableReason>;

    /// Adiciona um artefato com [`crate::ArtifactValue`] tipado (sem blob).
    async fn add_artifact_value(
        &mut self,
        spec: ArtifactSpec,
    ) -> Result<Artifact, RetryableReason>;

    /// Adiciona uma evidência derivada a partir de bytes já em memória.
    ///
    /// O `source_key` final é `{parent.source_key}::{spec.id}`.
    async fn add_evidence(
        &mut self,
        spec: DerivedEvidenceSpec,
        data: bytes::Bytes,
    ) -> Result<DerivedEvidence, RetryableReason>;

    /// Adiciona uma evidência derivada a partir de um stream — sempre grava em
    /// arquivo temporário (`StoredTemp`).
    async fn add_evidence_from_reader(
        &mut self,
        spec: DerivedEvidenceSpec,
        file_name: &str,
        reader: &mut (dyn tokio::io::AsyncRead + Send + Unpin),
    ) -> Result<DerivedEvidence, RetryableReason>;

    /// Consome a sessão e retorna paginações, artefatos e evidências acumulados.
    fn into_result(self) -> ExtractResult
    where
        Self: Sized;

    /// Registra um evento de observabilidade da sessão.
    fn event(
        &mut self,
        level: SessionEventLevel,
        message: &str,
        properties: serde_json::Value,
    );
}
