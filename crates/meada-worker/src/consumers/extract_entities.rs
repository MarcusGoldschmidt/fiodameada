use meada_bus::{AsyncConsumer, Packet};
use meada_core::RuntimeError;

use crate::context::WorkerContext;
use crate::messages::ExtractEntitiesMessage;
use crate::service::handle_extract_entities;
use crate::util::parse_job_id;

pub struct ExtractEntitiesConsumer {
    ctx: WorkerContext,
}

impl ExtractEntitiesConsumer {
    pub fn new(ctx: WorkerContext) -> Self {
        Self { ctx }
    }
}

#[async_trait::async_trait]
impl AsyncConsumer<ExtractEntitiesMessage> for ExtractEntitiesConsumer {
    async fn consume(&self, packet: Packet<ExtractEntitiesMessage>) -> Result<(), RuntimeError> {
        let job_id = parse_job_id(&packet.id).ok();
        handle_extract_entities(&self.ctx, job_id, packet.data.0).await
    }
}
