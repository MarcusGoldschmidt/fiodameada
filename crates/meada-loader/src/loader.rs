use crate::error::LoaderError;
use crate::pagination::Pagination;
use crate::session::LoaderSession;

/// Um loader coleta evidências de uma fonte externa.
///
/// Dada uma paginação, produz N próximas paginações e N itens — acumulados na
/// [`LoaderSession`] — ou um [`LoaderError`]. O loader não decide a verdade do
/// dado: apenas coleta.
#[async_trait::async_trait]
pub trait Loader: Send + Sync {
    /// Identificador estável do loader: "http", "filesystem", "sitemap", etc.
    fn kind(&self) -> &'static str;

    async fn load(
        &self,
        session: &mut dyn LoaderSession,
        pagination: Pagination,
    ) -> Result<(), LoaderError>;
}
