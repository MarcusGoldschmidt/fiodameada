use meada_bus::Message;
use meada_core::{
    DispatchEvidencePayload, KIND_DISPATCH_EVIDENCE, KIND_LOAD_PAGINATION, KIND_RUN_EXTRACTOR,
    KIND_START_LOADER_RUN, LoadPaginationPayload, RunExtractorPayload, StartLoaderRunPayload,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StartLoaderRunMessage(pub StartLoaderRunPayload);

impl Message for StartLoaderRunMessage {
    fn topic() -> &'static str {
        KIND_START_LOADER_RUN
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LoadPaginationMessage(pub LoadPaginationPayload);

impl Message for LoadPaginationMessage {
    fn topic() -> &'static str {
        KIND_LOAD_PAGINATION
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DispatchEvidenceMessage(pub DispatchEvidencePayload);

impl Message for DispatchEvidenceMessage {
    fn topic() -> &'static str {
        KIND_DISPATCH_EVIDENCE
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RunExtractorMessage(pub RunExtractorPayload);

impl Message for RunExtractorMessage {
    fn topic() -> &'static str {
        KIND_RUN_EXTRACTOR
    }
}
