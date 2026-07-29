use schemars::JsonSchema;
use serde::Deserialize;

use meada_core::{RetrieveFilters, RetrieveMode};

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RetrieveModeParam {
    Keyword,
    Semantic,
    Hybrid,
}

impl From<RetrieveModeParam> for RetrieveMode {
    fn from(value: RetrieveModeParam) -> Self {
        match value {
            RetrieveModeParam::Keyword => RetrieveMode::Keyword,
            RetrieveModeParam::Semantic => RetrieveMode::Semantic,
            RetrieveModeParam::Hybrid => RetrieveMode::Hybrid,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
pub struct RetrieveFiltersParam {
    pub mime_type: Option<String>,
    pub source_kind: Option<String>,
    pub evidence_id: Option<String>,
}

impl From<RetrieveFiltersParam> for RetrieveFilters {
    fn from(value: RetrieveFiltersParam) -> Self {
        RetrieveFilters {
            mime_type: value.mime_type,
            source_kind: value.source_kind,
            evidence_id: value.evidence_id,
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CaseIdParams {
    #[schemars(description = "Case record id (e.g. cases:abc123)")]
    pub case_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct IdParams {
    #[schemars(description = "Record id")]
    pub id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListSourcesParams {
    #[schemars(description = "Optional case id filter")]
    pub case_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListEvidencesParams {
    pub case_id: Option<String>,
    pub source_id: Option<String>,
    pub parent_evidence_id: Option<String>,
    pub root_evidence_id: Option<String>,
    #[serde(default)]
    pub roots_only: bool,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListArtifactsParams {
    pub case_id: Option<String>,
    pub evidence_id: Option<String>,
    pub root_evidence_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListJobsParams {
    pub case_id: String,
    pub topic: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SearchEvidencesParams {
    pub case_id: String,
    #[schemars(description = "Search query (minimum 2 characters)")]
    pub q: String,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AskCaseParams {
    pub case_id: String,
    pub query: String,
    #[serde(default = "default_top_k")]
    pub top_k: u32,
    #[serde(default = "default_mode")]
    pub mode: RetrieveModeParam,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RetrieveChunksParams {
    pub case_id: String,
    pub query: String,
    pub mode: RetrieveModeParam,
    pub top_k: u32,
    #[serde(default)]
    pub filters: RetrieveFiltersParam,
}

fn default_top_k() -> u32 {
    10
}

fn default_mode() -> RetrieveModeParam {
    RetrieveModeParam::Hybrid
}
