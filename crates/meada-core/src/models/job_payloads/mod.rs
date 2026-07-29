use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::models::{ExtractorKind, Job};

pub fn parse_payload<T: DeserializeOwned>(job: &Job) -> Result<T, serde_json::Error> {
    serde_json::from_value(job.payload.clone())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FetchEvidencePayload {
    pub case_id: String,
    pub source_id: String,
    pub source_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartLoaderRunPayload {
    pub case_id: String,
    pub source_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadPaginationPayload {
    pub case_id: String,
    pub loader_run_id: String,
    pub pagination_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoreEvidencePayload {
    pub case_id: String,
    pub evidence_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DispatchEvidencePayload {
    pub case_id: String,
    pub evidence_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_evidence_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunExtractorPayload {
    pub case_id: String,
    pub evidence_id: String,
    pub extractor_kind: ExtractorKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractTextPayload {
    pub case_id: String,
    pub evidence_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunOcrPayload {
    pub case_id: String,
    pub evidence_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractEntitiesPayload {
    pub case_id: String,
    pub artifact_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractRelationsPayload {
    pub case_id: String,
    pub artifact_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateGraphPayload {
    pub case_id: String,
    pub relation_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IndexEmbeddingsPayloadValue {
    Evidence {
        case_id: String,
        evidence_id: String,
    },
    Artifact {
        case_id: String,
        evidence_id: String,
        artifact_id: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexEmbeddingsPayload {
    pub case_id: String,
    pub value: IndexEmbeddingsPayloadValue,
}

pub const KIND_FETCH_EVIDENCE: &str = "fetch_evidence";
pub const KIND_START_LOADER_RUN: &str = "start_loader_run";
pub const KIND_LOAD_PAGINATION: &str = "load_pagination";
pub const KIND_STORE_EVIDENCE: &str = "store_evidence";
pub const KIND_DISPATCH_EVIDENCE: &str = "dispatch_evidence";
pub const KIND_RUN_EXTRACTOR: &str = "run_extractor";
pub const KIND_INDEX_EMBEDDINGS: &str = "index_embeddings";
pub const KIND_EXTRACT_ENTITIES: &str = "extract_entities";
pub const KIND_EXTRACT_RELATIONS: &str = "extract_relations";
pub const KIND_UPDATE_GRAPH: &str = "update_graph";
