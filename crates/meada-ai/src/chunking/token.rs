use meada_core::ChunkingConfig;

use super::{ChunkInput, ChunkOutput, Chunker, content_hash};

pub struct TokenChunker {
    max_chars: usize,
    overlap_chars: usize,
}

impl TokenChunker {
    pub fn new(config: &ChunkingConfig) -> Self {
        let max_chars = (config.max_tokens as usize).saturating_mul(4).max(1);
        let overlap_chars = (config.overlap as usize).saturating_mul(4);
        Self {
            max_chars,
            overlap_chars,
        }
    }
}

impl Chunker for TokenChunker {
    fn chunk(&self, input: &ChunkInput) -> Vec<ChunkOutput> {
        let text = input.text.trim();
        if text.is_empty() {
            return Vec::new();
        }

        let paragraphs: Vec<&str> = if text.contains("\n\n") {
            text.split("\n\n")
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .collect()
        } else {
            vec![text]
        };

        let mut outputs = Vec::new();
        let mut chunk_index = 0u32;
        let mut cursor = input.span_base;

        for paragraph in paragraphs {
            if paragraph.len() <= self.max_chars {
                let span_start = cursor;
                let span_end = cursor + paragraph.len() as u32;
                outputs.push(ChunkOutput {
                    chunk_index,
                    text: paragraph.to_string(),
                    span_start,
                    span_end,
                    content_hash: content_hash(paragraph),
                });
                chunk_index += 1;
                cursor = span_end.saturating_add(2);
                continue;
            }

            let mut start = 0usize;
            while start < paragraph.len() {
                let end = (start + self.max_chars).min(paragraph.len());
                let piece = paragraph[start..end].trim();
                if !piece.is_empty() {
                    let span_start = cursor + start as u32;
                    let span_end = span_start + piece.len() as u32;
                    outputs.push(ChunkOutput {
                        chunk_index,
                        text: piece.to_string(),
                        span_start,
                        span_end,
                        content_hash: content_hash(piece),
                    });
                    chunk_index += 1;
                }
                if end >= paragraph.len() {
                    break;
                }
                start = end.saturating_sub(self.overlap_chars);
            }
            cursor = cursor.saturating_add(paragraph.len() as u32 + 2);
        }

        outputs
    }
}

#[cfg(test)]
mod tests {
    use meada_core::{ChunkSourceKind, ChunkingConfig};

    use super::*;

    #[test]
    fn splits_long_paragraph_with_overlap() {
        let chunker = TokenChunker::new(&ChunkingConfig {
            max_tokens: 8,
            overlap: 2,
        });
        let text = "a".repeat(40);
        let outputs = chunker.chunk(&ChunkInput {
            text,
            source_kind: ChunkSourceKind::EvidenceBody,
            span_base: 0,
        });
        assert!(outputs.len() > 1);
        assert_eq!(outputs[0].span_start, 0);
    }

    #[test]
    fn preserves_paragraph_boundaries() {
        let chunker = TokenChunker::new(&ChunkingConfig::default());
        let outputs = chunker.chunk(&ChunkInput {
            text: "First paragraph.\n\nSecond paragraph.".to_string(),
            source_kind: ChunkSourceKind::EvidenceBody,
            span_base: 0,
        });
        assert_eq!(outputs.len(), 2);
        assert!(outputs[0].text.contains("First"));
        assert!(outputs[1].text.contains("Second"));
    }
}
