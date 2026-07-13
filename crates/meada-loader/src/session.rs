use crate::error::RetryableReason;
use crate::item::{Item, ItemSpec};
use crate::pagination::{Pagination, PaginationKind};
use crate::result::LoadResult;
use meada_core::SessionEventLevel;

/// Sessão de uma invocação de [`crate::Loader::load`].
///
/// Acumula os itens e as próximas paginações descobertas pelo loader, gerencia
/// os arquivos temporários da sessão e decide se o conteúdo de cada item fica
/// inline (RAM) ou em arquivo temporário, com base no threshold configurado
/// na criação da sessão pelo runtime.
///
/// O loader nunca monta [`crate::ItemContent`] nem [`LoadResult`] diretamente:
/// ele só fornece [`ItemSpec`] + dados e enfileira paginações.
#[async_trait::async_trait]
pub trait LoaderSession: Send {
    /// Paginação atual sendo processada (input do load).
    fn current_pagination(&self) -> &Pagination;

    /// Enfileira uma paginação para processamento futuro.
    fn add_page(&mut self, pagination: Pagination);

    /// Atalho: enfileira uma paginação filha da paginação atual.
    fn add_child_page(&mut self, key: &str, kind: PaginationKind) {
        let page = self.current_pagination().child(key, kind);
        self.add_page(page);
    }

    /// Adiciona um item a partir de bytes já em memória.
    ///
    /// A sessão decide: `Inline` se o tamanho couber no threshold,
    /// senão grava em arquivo temporário (`StoredTemp`).
    async fn add_item(
        &mut self,
        spec: ItemSpec,
        data: bytes::Bytes,
    ) -> Result<Item, RetryableReason>;

    /// Adiciona um item a partir de um stream — sempre grava em arquivo
    /// temporário (`StoredTemp`). Usar para downloads grandes ou quando o
    /// tamanho é desconhecido upfront.
    async fn add_item_from_reader(
        &mut self,
        spec: ItemSpec,
        file_name: &str,
        reader: &mut (dyn tokio::io::AsyncRead + Send + Unpin),
    ) -> Result<Item, RetryableReason>;

    /// Adiciona um item cujo conteúdo permanece no path indicado.
    /// A sessão stat o arquivo para obter size e registra Referenced — sem ler/copiar bytes.
    async fn add_item_by_reference(
        &mut self,
        spec: ItemSpec,
        path: &str,
    ) -> Result<Item, RetryableReason>;

    /// Consome a sessão e retorna as paginações e itens acumulados.
    fn into_result(self) -> LoadResult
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
