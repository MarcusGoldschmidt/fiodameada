use meada_bus::{AsyncConsumer, Packet};
use meada_core::RuntimeError;

use crate::context::WorkerContext;
use crate::messages::UpdateGraphMessage;
use crate::service::handle_update_graph;
use crate::util::parse_job_id;

pub struct UpdateGraphConsumer {
    ctx: WorkerContext,
}

impl UpdateGraphConsumer {
    pub fn new(ctx: WorkerContext) -> Self {
        Self { ctx }
    }
}

#[async_trait::async_trait]
impl AsyncConsumer<UpdateGraphMessage> for UpdateGraphConsumer {
    async fn consume(&self, packet: Packet<UpdateGraphMessage>) -> Result<(), RuntimeError> {
        let job_id = parse_job_id(&packet.id).ok();
        handle_update_graph(&self.ctx, job_id, packet.data.0).await
    }
}
