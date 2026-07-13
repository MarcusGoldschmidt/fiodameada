use crate::artifact::Artifact;
use crate::derived_evidence::DerivedEvidence;
use crate::pagination::Pagination;

/// Resultado acumulado de uma invocação de [`crate::Extractor::extract`],
/// produzido por [`crate::ExtractorSession::into_result`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ExtractResult {
    /// Próximas paginações descobertas — o runtime enfileira um job por page.
    pub pages: Vec<Pagination>,
    /// Artefatos produzidos nesta invocação.
    pub artifacts: Vec<Artifact>,
    /// Evidências derivadas descobertas — o runtime persiste e enfileira dispatch.
    pub evidences: Vec<DerivedEvidence>,
}
