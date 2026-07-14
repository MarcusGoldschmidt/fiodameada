use meada_bus::{AsyncConsumer, Packet};
use meada_core::RuntimeError;

use crate::context::WorkerContext;
use crate::messages::IndexEmbeddingsMessage;
use crate::service::handle_index_embeddings;
use crate::util::parse_job_id;

pub struct IndexEmbeddingsConsumer {
    ctx: WorkerContext,
}

impl IndexEmbeddingsConsumer {
    pub fn new(ctx: WorkerContext) -> Self {
        Self { ctx }
    }
}

#[async_trait::async_trait]
impl AsyncConsumer<IndexEmbeddingsMessage> for IndexEmbeddingsConsumer {
    async fn consume(&self, packet: Packet<IndexEmbeddingsMessage>) -> Result<(), RuntimeError> {
        let job_id = parse_job_id(&packet.id).ok();
        handle_index_embeddings(&self.ctx, job_id, packet.data.0).await
    }
}
