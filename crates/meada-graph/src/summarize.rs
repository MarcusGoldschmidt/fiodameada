use meada_ai::GenerationProvider;
use meada_core::{
    Company, EntityRecord, GraphCommunitiesConfig, LlmCallDraft, Organization, Person,
};
use meada_db::{DB, entities};
use surrealdb::types::{RecordId, ToSql};

use crate::community::Community;

pub struct CommunitySummaryResult {
    pub summary: String,
    pub call: LlmCallDraft,
    pub prompt: String,
}

pub async fn summarize_community(
    db: &DB,
    case_id: &RecordId,
    community: &Community,
    config: &GraphCommunitiesConfig,
    generator: &dyn GenerationProvider,
) -> anyhow::Result<CommunitySummaryResult> {
    let mut entity_lines = Vec::new();
    for entity_id in &community.entity_ids {
        if let Some(line) = describe_entity(db, entity_id).await? {
            entity_lines.push(line);
        }
    }

    let relations = entities::list_relations_by_case(db, case_id, &Default::default()).await?;
    let relation_lines: Vec<String> = relations
        .iter()
        .filter(|relation| community.relation_ids.contains(&relation.id))
        .map(|relation| {
            format!(
                "{:?} between {} and {}",
                relation.kind,
                relation.from_id.to_sql(),
                relation.to_id.to_sql()
            )
        })
        .collect();

    let prompt = format!(
        "Summarize this entity community for an investigation case in at most {} tokens. \
         Be factual and mention key actors and connections.\n\nEntities:\n{}\n\nRelations:\n{}\n\nSummary:",
        config.summary_max_tokens,
        entity_lines.join("\n"),
        relation_lines.join("\n")
    );

    let llm_result = generator
        .ask(
            "Summarize this community",
            &[("community".to_string(), prompt.clone())],
        )
        .await?;

    let answer = llm_result.value?;
    let call = llm_result
        .call
        .ok_or_else(|| anyhow::anyhow!("missing llm call draft"))?;

    Ok(CommunitySummaryResult {
        summary: answer.answer,
        call,
        prompt,
    })
}

async fn describe_entity(
    db: &DB,
    entity_id: &RecordId,
) -> anyhow::Result<Option<String>> {
    let table = entity_id.table.as_str();
    match table {
        "person" => {
            if let Some(entity) = entities::get_entity::<Person>(db, entity_id).await? {
                return Ok(Some(format!("Person: {}", entity.display_name())));
            }
        }
        "company" => {
            if let Some(entity) = entities::get_entity::<Company>(db, entity_id).await? {
                return Ok(Some(format!("Company: {}", entity.display_name())));
            }
        }
        "organization" => {
            if let Some(entity) = entities::get_entity::<Organization>(db, entity_id).await? {
                return Ok(Some(format!("Organization: {}", entity.display_name())));
            }
        }
        _ => {}
    }
    Ok(None)
}
