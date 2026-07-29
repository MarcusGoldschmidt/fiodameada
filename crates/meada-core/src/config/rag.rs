use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RagConfig {
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub chunking: ChunkingConfig,
    #[serde(default)]
    pub embedding: EmbeddingConfig,
    #[serde(default)]
    pub retrieval: RetrievalConfig,
    #[serde(default)]
    pub generation: GenerationConfig,
    #[serde(default)]
    pub graph: GraphConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GraphConfig {
    #[serde(default = "default_graph_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub extraction: GraphExtractionConfig,
    #[serde(default)]
    pub communities: GraphCommunitiesConfig,
    #[serde(default)]
    pub retrieval: GraphRetrievalConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GraphInvestigatorConfig {
    #[serde(default = "default_investigator_enabled")]
    pub enabled: bool,
    #[serde(default = "default_investigator_max_rounds")]
    pub max_rounds: u32,
    #[serde(default = "default_investigator_top_k")]
    pub top_k: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GraphExtractionConfig {
    #[serde(default = "default_generation_provider")]
    pub provider: String,
    #[serde(default = "default_static_extraction_enabled")]
    pub static_enabled: bool,
    #[serde(default = "default_ollama_base_url")]
    pub base_url: String,
    #[serde(default = "default_generation_model")]
    pub model: String,
    #[serde(default = "default_temperature")]
    pub temperature: f64,
    #[serde(default)]
    pub investigator: GraphInvestigatorConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GraphCommunitiesConfig {
    #[serde(default = "default_min_community_size")]
    pub min_size: u32,
    #[serde(default = "default_summary_max_tokens")]
    pub summary_max_tokens: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GraphRetrievalConfig {
    #[serde(default = "default_graph_hops")]
    pub graph_hops: u32,
    #[serde(default = "default_community_top_k")]
    pub community_top_k: u32,
    #[serde(default = "default_chunk_weight")]
    pub chunk_weight: f64,
    #[serde(default = "default_graph_weight")]
    pub graph_weight: f64,
    #[serde(default = "default_community_weight")]
    pub community_weight: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChunkingConfig {
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,
    #[serde(default = "default_overlap")]
    pub overlap: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EmbeddingConfig {
    #[serde(default = "default_embedding_provider")]
    pub provider: String,
    #[serde(default = "default_ollama_base_url")]
    pub base_url: String,
    #[serde(default = "default_embedding_model")]
    pub model: String,
    #[serde(default = "default_embedding_dimensions")]
    pub dimensions: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RetrievalConfig {
    #[serde(default = "default_bm25_weight")]
    pub bm25_weight: f64,
    #[serde(default = "default_vector_weight")]
    pub vector_weight: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GenerationConfig {
    #[serde(default = "default_generation_provider")]
    pub provider: String,
    #[serde(default = "default_ollama_base_url")]
    pub base_url: String,
    #[serde(default = "default_generation_model")]
    pub model: String,
    #[serde(default = "default_temperature")]
    pub temperature: f64,
}

fn default_enabled() -> bool {
    true
}

fn default_max_tokens() -> u32 {
    512
}

fn default_overlap() -> u32 {
    64
}

fn default_embedding_provider() -> String {
    "mock".to_string()
}

fn default_generation_provider() -> String {
    "mock".to_string()
}

fn default_static_extraction_enabled() -> bool {
    true
}

fn default_ollama_base_url() -> String {
    "http://localhost:11434".to_string()
}

fn default_embedding_model() -> String {
    "nomic-embed-text".to_string()
}

fn default_generation_model() -> String {
    "llama3.2".to_string()
}

fn default_embedding_dimensions() -> u32 {
    768
}

fn default_bm25_weight() -> f64 {
    1.0
}

fn default_vector_weight() -> f64 {
    1.0
}

fn default_temperature() -> f64 {
    0.1
}

fn default_investigator_enabled() -> bool {
    true
}

fn default_investigator_max_rounds() -> u32 {
    3
}

fn default_investigator_top_k() -> u32 {
    5
}

fn default_graph_enabled() -> bool {
    true
}

fn default_min_community_size() -> u32 {
    3
}

fn default_summary_max_tokens() -> u32 {
    512
}

fn default_graph_hops() -> u32 {
    2
}

fn default_community_top_k() -> u32 {
    3
}

fn default_chunk_weight() -> f64 {
    1.0
}

fn default_graph_weight() -> f64 {
    0.8
}

fn default_community_weight() -> f64 {
    0.6
}

impl Default for ChunkingConfig {
    fn default() -> Self {
        Self {
            max_tokens: default_max_tokens(),
            overlap: default_overlap(),
        }
    }
}

impl Default for EmbeddingConfig {
    fn default() -> Self {
        Self {
            provider: default_embedding_provider(),
            base_url: default_ollama_base_url(),
            model: default_embedding_model(),
            dimensions: default_embedding_dimensions(),
        }
    }
}

impl Default for RetrievalConfig {
    fn default() -> Self {
        Self {
            bm25_weight: default_bm25_weight(),
            vector_weight: default_vector_weight(),
        }
    }
}

impl Default for GenerationConfig {
    fn default() -> Self {
        Self {
            provider: default_generation_provider(),
            base_url: default_ollama_base_url(),
            model: default_generation_model(),
            temperature: default_temperature(),
        }
    }
}

impl Default for GraphInvestigatorConfig {
    fn default() -> Self {
        Self {
            enabled: default_investigator_enabled(),
            max_rounds: default_investigator_max_rounds(),
            top_k: default_investigator_top_k(),
        }
    }
}

impl Default for GraphExtractionConfig {
    fn default() -> Self {
        Self {
            provider: default_generation_provider(),
            static_enabled: default_static_extraction_enabled(),
            base_url: default_ollama_base_url(),
            model: default_generation_model(),
            temperature: default_temperature(),
            investigator: GraphInvestigatorConfig::default(),
        }
    }
}

impl Default for GraphCommunitiesConfig {
    fn default() -> Self {
        Self {
            min_size: default_min_community_size(),
            summary_max_tokens: default_summary_max_tokens(),
        }
    }
}

impl Default for GraphRetrievalConfig {
    fn default() -> Self {
        Self {
            graph_hops: default_graph_hops(),
            community_top_k: default_community_top_k(),
            chunk_weight: default_chunk_weight(),
            graph_weight: default_graph_weight(),
            community_weight: default_community_weight(),
        }
    }
}

impl Default for GraphConfig {
    fn default() -> Self {
        Self {
            enabled: default_graph_enabled(),
            extraction: GraphExtractionConfig::default(),
            communities: GraphCommunitiesConfig::default(),
            retrieval: GraphRetrievalConfig::default(),
        }
    }
}

impl Default for RagConfig {
    fn default() -> Self {
        Self {
            enabled: default_enabled(),
            chunking: ChunkingConfig::default(),
            embedding: EmbeddingConfig::default(),
            retrieval: RetrievalConfig::default(),
            generation: GenerationConfig::default(),
            graph: GraphConfig::default(),
        }
    }
}

impl RagConfig {
    pub fn from_metadata(metadata: &Value) -> Self {
        metadata
            .get("rag")
            .and_then(|value| serde_json::from_value(value.clone()).ok())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn from_metadata_parses_rag_block() {
        let metadata = json!({
            "rag": {
                "enabled": false,
                "chunking": { "max_tokens": 256 }
            }
        });
        let config = RagConfig::from_metadata(&metadata);
        assert!(!config.enabled);
        assert_eq!(config.chunking.max_tokens, 256);
    }

    #[test]
    fn from_metadata_parses_graph_block() {
        let metadata = json!({
            "rag": {
                "enabled": true,
                "graph": {
                    "enabled": true,
                    "retrieval": { "graph_hops": 3 }
                }
            }
        });
        let config = RagConfig::from_metadata(&metadata);
        assert!(config.graph.enabled);
        assert_eq!(config.graph.retrieval.graph_hops, 3);
    }

    #[test]
    fn from_metadata_parses_investigator_block() {
        let metadata = json!({
            "rag": {
                "enabled": true,
                "graph": {
                    "enabled": true,
                    "extraction": {
                        "provider": "ollama",
                        "investigator": { "max_rounds": 5, "top_k": 8 }
                    }
                }
            }
        });
        let config = RagConfig::from_metadata(&metadata);
        assert!(config.graph.extraction.investigator.enabled);
        assert_eq!(config.graph.extraction.investigator.max_rounds, 5);
        assert_eq!(config.graph.extraction.investigator.top_k, 8);
    }

    #[test]
    fn investigator_defaults() {
        let config = GraphInvestigatorConfig::default();
        assert!(config.enabled);
        assert_eq!(config.max_rounds, 3);
        assert_eq!(config.top_k, 5);
    }
}
