use meada_bus::{AsyncConsumer, Packet};
use meada_core::RuntimeError;

use crate::context::WorkerContext;
use crate::messages::StartLoaderRunMessage;
use crate::service::handle_start_loader_run;
use crate::util::parse_job_id;

pub struct StartLoaderRunConsumer {
    ctx: WorkerContext,
}

impl StartLoaderRunConsumer {
    pub fn new(ctx: WorkerContext) -> Self {
        Self { ctx }
    }
}

#[async_trait::async_trait]
impl AsyncConsumer<StartLoaderRunMessage> for StartLoaderRunConsumer {
    async fn consume(&self, packet: Packet<StartLoaderRunMessage>) -> Result<(), RuntimeError> {
        let job_id = parse_job_id(&packet.id).ok();
        handle_start_loader_run(&self.ctx, job_id, packet.data.0).await
    }
}
