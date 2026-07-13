use meada_bus::{AsyncConsumer, Packet};
use meada_core::RuntimeError;

use crate::context::WorkerContext;
use crate::messages::DispatchEvidenceMessage;
use crate::service::handle_dispatch_evidence;
use crate::util::parse_job_id;

pub struct DispatchEvidenceConsumer {
    ctx: WorkerContext,
}

impl DispatchEvidenceConsumer {
    pub fn new(ctx: WorkerContext) -> Self {
        Self { ctx }
    }
}

#[async_trait::async_trait]
impl AsyncConsumer<DispatchEvidenceMessage> for DispatchEvidenceConsumer {
    async fn consume(&self, packet: Packet<DispatchEvidenceMessage>) -> Result<(), RuntimeError> {
        let job_id = parse_job_id(&packet.id).ok();
        handle_dispatch_evidence(&self.ctx, job_id, packet.data.0).await
    }
}
