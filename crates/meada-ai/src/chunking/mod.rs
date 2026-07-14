use sha2::{Digest, Sha256};

use meada_core::ChunkSourceKind;

#[derive(Debug, Clone)]
pub struct ChunkInput {
    pub text: String,
    pub source_kind: ChunkSourceKind,
    pub span_base: u32,
}

#[derive(Debug, Clone)]
pub struct ChunkOutput {
    pub chunk_index: u32,
    pub text: String,
    pub span_start: u32,
    pub span_end: u32,
    pub content_hash: String,
}

pub trait Chunker {
    fn chunk(&self, input: &ChunkInput) -> Vec<ChunkOutput>;
}

pub fn content_hash(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    format!("{:x}", digest)
}

pub mod token;

pub use token::TokenChunker;
