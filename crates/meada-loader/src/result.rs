use crate::item::Item;
use crate::pagination::Pagination;

/// Resultado acumulado de uma invocação de [`crate::Loader::load`],
/// produzido por [`crate::LoaderSession::into_result`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LoadResult {
    /// Próximas paginações descobertas — o runtime enfileira um job por page.
    pub pages: Vec<Pagination>,
    /// Itens coletados nesta invocação.
    pub items: Vec<Item>,
}
