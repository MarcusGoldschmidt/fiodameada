use meada_core::GraphContextHit;

pub fn merge_context_blocks(
    chunk_blocks: &[(String, String)],
    graph_blocks: &[(String, String)],
) -> Vec<(String, String)> {
    let mut merged = chunk_blocks.to_vec();
    merged.extend(graph_blocks.iter().cloned());
    merged
}

pub fn enrich_citations_from_graph(
    citations: &mut [meada_ai::RagCitation],
    graph_context: &[GraphContextHit],
) {
    for citation in citations.iter_mut() {
        if citation.chunk_id.starts_with("graph:") || citation.chunk_id.starts_with("community:") {
            if let Some(hit) = graph_context.iter().find(|hit| {
                citation
                    .chunk_id
                    .ends_with(hit.community_id.as_deref().unwrap_or(""))
                    || hit
                        .relation_ids
                        .iter()
                        .any(|id| citation.chunk_id.contains(id))
            }) {
                citation.entity_ids = hit.entity_ids.clone();
                citation.relation_ids = hit.relation_ids.clone();
            }
        }
    }
}
