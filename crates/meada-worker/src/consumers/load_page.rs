use meada_bus::{AsyncConsumer, Packet};
use meada_core::RuntimeError;

use crate::context::WorkerContext;
use crate::messages::LoadPaginationMessage;
use crate::service::handle_load_pagination;
use crate::util::parse_job_id;

pub struct LoadPaginationConsumer {
    ctx: WorkerContext,
}

impl LoadPaginationConsumer {
    pub fn new(ctx: WorkerContext) -> Self {
        Self { ctx }
    }
}

#[async_trait::async_trait]
impl AsyncConsumer<LoadPaginationMessage> for LoadPaginationConsumer {
    async fn consume(&self, packet: Packet<LoadPaginationMessage>) -> Result<(), RuntimeError> {
        let job_id = parse_job_id(&packet.id).ok();
        handle_load_pagination(&self.ctx, job_id, packet.data.0).await
    }
}
