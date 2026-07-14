use meada_bus::{AsyncConsumer, Packet};
use meada_core::RuntimeError;

use crate::context::WorkerContext;
use crate::messages::ExtractRelationsMessage;
use crate::service::handle_extract_relations;
use crate::util::parse_job_id;

pub struct ExtractRelationsConsumer {
    ctx: WorkerContext,
}

impl ExtractRelationsConsumer {
    pub fn new(ctx: WorkerContext) -> Self {
        Self { ctx }
    }
}

#[async_trait::async_trait]
impl AsyncConsumer<ExtractRelationsMessage> for ExtractRelationsConsumer {
    async fn consume(&self, packet: Packet<ExtractRelationsMessage>) -> Result<(), RuntimeError> {
        let job_id = parse_job_id(&packet.id).ok();
        handle_extract_relations(&self.ctx, job_id, packet.data.0).await
    }
}
