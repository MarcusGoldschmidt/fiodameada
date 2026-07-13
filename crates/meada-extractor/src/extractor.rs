use crate::error::ExtractorError;
use crate::evidence::EvidenceInput;
use crate::pagination::Pagination;
use crate::session::ExtractorSession;

/// Um extractor transforma uma evidência em artefatos e/ou evidências derivadas.
///
/// Dada uma evidência e uma paginação, produz artefatos, evidências filhas e
/// próximas paginações — acumulados na [`ExtractorSession`] — ou um
/// [`ExtractorError`].
#[async_trait::async_trait]
pub trait Extractor: Send + Sync {
    /// Identificador estável do extractor: "text", "ocr", "metadata", etc.
    fn kind(&self) -> &'static str;

    async fn extract(
        &self,
        session: &mut dyn ExtractorSession,
        evidence: EvidenceInput,
        pagination: Pagination,
    ) -> Result<(), ExtractorError>;
}
