use meada_core::{
    Company, Document, EntityRecord, Event, Location, Organization, Person, Relation, Role,
    SubgraphEdgeView, SubgraphNodeView, SubgraphView, Value,
};
use meada_db::{DB, entities};
use surrealdb::types::RecordId;

pub async fn build_subgraph(
    db: &DB,
    seed_entity_id: &RecordId,
    depth: u32,
) -> anyhow::Result<SubgraphView> {
    let mut entity_ids = std::collections::HashSet::new();
    entity_ids.insert(record_key(seed_entity_id));

    let mut frontier = vec![seed_entity_id.clone()];
    let mut relations = Vec::new();

    for _ in 0..depth {
        let mut next = Vec::new();
        for entity_id in &frontier {
            let entity_relations = entities::list_relations_for_entity(db, entity_id).await?;
            for relation in entity_relations {
                if !relations.iter().any(|existing: &Relation| existing.id == relation.id) {
                    relations.push(relation.clone());
                }
                for neighbor in [&relation.from_id, &relation.to_id] {
                    let key = record_key(neighbor);
                    if entity_ids.insert(key) {
                        next.push(neighbor.clone());
                    }
                }
            }
        }
        frontier = next;
        if frontier.is_empty() {
            break;
        }
    }

    let mut nodes = Vec::new();
    let all_ids: Vec<RecordId> = entity_ids
        .iter()
        .filter_map(|key| parse_record_key(key))
        .collect();

    for entity_id in all_ids {
        if let Some(node) = load_node(db, &entity_id).await? {
            nodes.push(node);
        }
    }

    let edges = relations
        .into_iter()
        .map(|relation| SubgraphEdgeView {
            id: relation.id.to_sql(),
            kind: relation.kind,
            from_id: relation.from_id.to_sql(),
            to_id: relation.to_id.to_sql(),
            confidence: relation.confidence,
        })
        .collect();

    Ok(SubgraphView { nodes, edges })
}

async fn load_node(db: &DB, entity_id: &RecordId) -> anyhow::Result<Option<SubgraphNodeView>> {
    let table = entity_id.table.as_str();
    match table {
        "person" => {
            if let Some(entity) = entities::get_entity::<Person>(db, entity_id).await? {
                return Ok(Some(node_view(entity_id, "person", entity.display_name())));
            }
        }
        "company" => {
            if let Some(entity) = entities::get_entity::<Company>(db, entity_id).await? {
                return Ok(Some(node_view(entity_id, "company", entity.display_name())));
            }
        }
        "organization" => {
            if let Some(entity) = entities::get_entity::<Organization>(db, entity_id).await? {
                return Ok(Some(node_view(
                    entity_id,
                    "organization",
                    entity.display_name(),
                )));
            }
        }
        "document" => {
            if let Some(entity) = entities::get_entity::<Document>(db, entity_id).await? {
                return Ok(Some(node_view(entity_id, "document", entity.display_name())));
            }
        }
        "event" => {
            if let Some(entity) = entities::get_entity::<Event>(db, entity_id).await? {
                return Ok(Some(node_view(entity_id, "event", entity.display_name())));
            }
        }
        "role" => {
            if let Some(entity) = entities::get_entity::<Role>(db, entity_id).await? {
                return Ok(Some(node_view(entity_id, "role", entity.display_name())));
            }
        }
        "location" => {
            if let Some(entity) = entities::get_entity::<Location>(db, entity_id).await? {
                return Ok(Some(node_view(entity_id, "location", entity.display_name())));
            }
        }
        "value" => {
            if let Some(entity) = entities::get_entity::<Value>(db, entity_id).await? {
                return Ok(Some(node_view(entity_id, "value", entity.display_name())));
            }
        }
        _ => {}
    }
    Ok(None)
}

fn node_view(entity_id: &RecordId, entity_type: &str, display_name: &str) -> SubgraphNodeView {
    SubgraphNodeView {
        id: entity_id.to_sql(),
        entity_type: entity_type.to_string(),
        display_name: display_name.to_string(),
    }
}

pub async fn seed_entities_from_query(
    db: &DB,
    case_id: &RecordId,
    query: &str,
    limit: u32,
) -> anyhow::Result<Vec<RecordId>> {
    let entity_ids = entities::list_entity_ids_by_case(db, case_id, None).await?;
    let query_lower = query.to_ascii_lowercase();
    let terms: Vec<&str> = query_lower.split_whitespace().filter(|t| !t.is_empty()).collect();

    let mut scored: Vec<(RecordId, usize)> = Vec::new();
    for entity_id in entity_ids {
        if let Some(node) = load_node(db, &entity_id).await? {
            let name_lower = node.display_name.to_ascii_lowercase();
            let hits = terms
                .iter()
                .filter(|term| name_lower.contains(**term))
                .count();
            if hits > 0 {
                scored.push((entity_id, hits));
            }
        }
    }

    scored.sort_by(|a, b| b.1.cmp(&a.1));
    Ok(scored
        .into_iter()
        .take(limit as usize)
        .map(|(id, _)| id)
        .collect())
}

fn record_key(id: &RecordId) -> String {
    id.to_sql()
}

fn parse_record_key(key: &str) -> Option<RecordId> {
    RecordId::parse_simple(key).ok()
}

use surrealdb::types::ToSql;
