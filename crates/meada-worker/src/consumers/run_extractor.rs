use meada_bus::{AsyncConsumer, Packet};
use meada_core::RuntimeError;

use crate::context::WorkerContext;
use crate::messages::RunExtractorMessage;
use crate::service::handle_run_extractor;
use crate::util::parse_job_id;

pub struct RunExtractorConsumer {
    ctx: WorkerContext,
}

impl RunExtractorConsumer {
    pub fn new(ctx: WorkerContext) -> Self {
        Self { ctx }
    }
}

#[async_trait::async_trait]
impl AsyncConsumer<RunExtractorMessage> for RunExtractorConsumer {
    async fn consume(&self, packet: Packet<RunExtractorMessage>) -> Result<(), RuntimeError> {
        let job_id = parse_job_id(&packet.id).ok();
        handle_run_extractor(&self.ctx, job_id, packet.data.0).await
    }
}
