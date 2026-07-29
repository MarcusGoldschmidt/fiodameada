use meada_core::{ChatMessageRole, LlmResult, RagAnswerView, RetrieveResponse};

use crate::generation::{GenerationProvider, RagAnswer, RagCitation};
use crate::util::record_id_key;

pub async fn build_ask_response(
    query: &str,
    retrieve: &RetrieveResponse,
    generator: &dyn GenerationProvider,
) -> anyhow::Result<RagAnswerView> {
    let result = build_ask_response_with_blocks(query, retrieve, &[], generator).await?;
    Ok(result.value?)
}

pub async fn build_ask_response_with_blocks(
    query: &str,
    retrieve: &RetrieveResponse,
    extra_blocks: &[(String, String)],
    generator: &dyn GenerationProvider,
) -> anyhow::Result<LlmResult<RagAnswerView>> {
    let result = generate_answer(query, &[], retrieve, extra_blocks, generator).await?;
    Ok(LlmResult {
        value: result.value.map(to_answer_view),
        call: result.call,
    })
}

pub async fn build_ask_response_with_history(
    query: &str,
    history: &[(ChatMessageRole, String)],
    retrieve: &RetrieveResponse,
    extra_blocks: &[(String, String)],
    generator: &dyn GenerationProvider,
) -> anyhow::Result<LlmResult<RagAnswer>> {
    generate_answer(query, history, retrieve, extra_blocks, generator).await
}

async fn generate_answer(
    query: &str,
    history: &[(ChatMessageRole, String)],
    retrieve: &RetrieveResponse,
    extra_blocks: &[(String, String)],
    generator: &dyn GenerationProvider,
) -> anyhow::Result<LlmResult<RagAnswer>> {
    let mut context_blocks: Vec<(String, String)> = retrieve
        .hits
        .iter()
        .map(|hit| (record_id_key(&hit.chunk.id), hit.chunk.text.clone()))
        .collect();
    context_blocks.extend(extra_blocks.iter().cloned());

    let mut result = generator
        .ask_with_history(query, history, &context_blocks)
        .await?;
    if let Ok(ref mut answer) = result.value {
        enrich_citations(answer, retrieve);
        if let Some(call) = result.call.as_mut() {
            call.parsed_output = serde_json::to_value(answer)?;
        }
    }
    Ok(result)
}

pub fn to_answer_view(answer: RagAnswer) -> RagAnswerView {
    RagAnswerView {
        answer: answer.answer,
        citations: answer
            .citations
            .into_iter()
            .map(|c| meada_core::RagCitationView {
                chunk_id: c.chunk_id,
                evidence_id: c.evidence_id,
                artifact_id: c.artifact_id,
                quote: c.quote,
                confidence: c.confidence,
                source_key: c.source_key,
                entity_ids: c.entity_ids,
                relation_ids: c.relation_ids,
            })
            .collect(),
        justification: answer.justification,
    }
}

fn enrich_citations(answer: &mut RagAnswer, retrieve: &RetrieveResponse) {
    for citation in &mut answer.citations {
        if let Some(hit) = retrieve
            .hits
            .iter()
            .find(|hit| record_id_key(&hit.chunk.id) == citation.chunk_id)
        {
            citation.evidence_id = record_id_key(&hit.chunk.evidence_id);
            citation.artifact_id = hit.chunk.artifact_id.as_ref().map(record_id_key);
            citation.source_key = hit.source_key.clone();
            if citation.quote.is_empty() {
                citation.quote = hit.chunk.text.chars().take(160).collect();
            }
        }
    }

    if answer.citations.is_empty() {
        answer.citations = retrieve
            .hits
            .iter()
            .take(3)
            .map(|hit| RagCitation {
                chunk_id: record_id_key(&hit.chunk.id),
                evidence_id: record_id_key(&hit.chunk.evidence_id),
                artifact_id: hit.chunk.artifact_id.as_ref().map(record_id_key),
                quote: hit.chunk.text.chars().take(160).collect(),
                confidence: hit.score.min(1.0).max(0.0),
                source_key: hit.source_key.clone(),
                entity_ids: Vec::new(),
                relation_ids: Vec::new(),
            })
            .collect();
    }
}
