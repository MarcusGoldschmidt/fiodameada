use meada_bus::Message;
use meada_core::{
    DispatchEvidencePayload, ExtractEntitiesPayload, ExtractRelationsPayload,
    IndexEmbeddingsPayload, KIND_DISPATCH_EVIDENCE, KIND_EXTRACT_ENTITIES, KIND_EXTRACT_RELATIONS,
    KIND_INDEX_EMBEDDINGS, KIND_LOAD_PAGINATION, KIND_RUN_EXTRACTOR, KIND_START_LOADER_RUN,
    KIND_UPDATE_GRAPH, LoadPaginationPayload, RunExtractorPayload, StartLoaderRunPayload,
    UpdateGraphPayload,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct IndexEmbeddingsMessage(pub IndexEmbeddingsPayload);

impl Message for IndexEmbeddingsMessage {
    fn topic() -> &'static str {
        KIND_INDEX_EMBEDDINGS
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ExtractEntitiesMessage(pub ExtractEntitiesPayload);

impl Message for ExtractEntitiesMessage {
    fn topic() -> &'static str {
        KIND_EXTRACT_ENTITIES
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ExtractRelationsMessage(pub ExtractRelationsPayload);

impl Message for ExtractRelationsMessage {
    fn topic() -> &'static str {
        KIND_EXTRACT_RELATIONS
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UpdateGraphMessage(pub UpdateGraphPayload);

impl Message for UpdateGraphMessage {
    fn topic() -> &'static str {
        KIND_UPDATE_GRAPH
    }
}
