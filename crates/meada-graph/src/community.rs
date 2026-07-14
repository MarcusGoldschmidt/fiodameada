use std::collections::{HashMap, HashSet, VecDeque};

use meada_core::Relation;
use meada_db::{DB, entities};
use surrealdb::types::{RecordId, ToSql};

#[derive(Debug, Clone)]
pub struct Community {
    pub label: String,
    pub entity_ids: Vec<RecordId>,
    pub relation_ids: Vec<RecordId>,
}

pub async fn detect_communities(
    db: &DB,
    case_id: &RecordId,
    min_size: u32,
) -> anyhow::Result<Vec<Community>> {
    let relations = entities::list_relations_by_case(db, case_id, &Default::default()).await?;
    if relations.is_empty() {
        return Ok(Vec::new());
    }

    let mut adjacency: HashMap<String, HashSet<String>> = HashMap::new();
    let mut relation_by_pair: HashMap<(String, String), Vec<RecordId>> = HashMap::new();

    for relation in &relations {
        let from = relation.from_id.to_sql();
        let to = relation.to_id.to_sql();
        adjacency.entry(from.clone()).or_default().insert(to.clone());
        adjacency.entry(to.clone()).or_default().insert(from.clone());
        relation_by_pair
            .entry(normalize_pair(&from, &to))
            .or_default()
            .push(relation.id.clone());
    }

    let mut visited = HashSet::new();
    let mut communities = Vec::new();
    let mut index = 0usize;

    for node in adjacency.keys().cloned().collect::<Vec<_>>() {
        if visited.contains(&node) {
            continue;
        }

        let component = bfs_component(&adjacency, &node, &mut visited);
        if component.len() < min_size as usize {
            continue;
        }

        index += 1;
        let entity_ids: Vec<RecordId> = component
            .iter()
            .filter_map(|key| RecordId::parse_simple(key).ok())
            .collect();

        let entity_set: HashSet<String> = component.iter().cloned().collect();
        let relation_ids = relations
            .iter()
            .filter(|relation| {
                entity_set.contains(&relation.from_id.to_sql())
                    && entity_set.contains(&relation.to_id.to_sql())
            })
            .map(|relation| relation.id.clone())
            .collect();

        communities.push(Community {
            label: format!("community-{index}"),
            entity_ids,
            relation_ids,
        });
    }

    Ok(communities)
}

fn bfs_component(
    adjacency: &HashMap<String, HashSet<String>>,
    start: &str,
    visited: &mut HashSet<String>,
) -> Vec<String> {
    let mut queue = VecDeque::from([start.to_string()]);
    let mut component = Vec::new();
    visited.insert(start.to_string());

    while let Some(node) = queue.pop_front() {
        component.push(node.clone());
        if let Some(neighbors) = adjacency.get(&node) {
            for neighbor in neighbors {
                if visited.insert(neighbor.clone()) {
                    queue.push_back(neighbor.clone());
                }
            }
        }
    }

    component
}

fn normalize_pair(a: &str, b: &str) -> (String, String) {
    if a <= b {
        (a.to_string(), b.to_string())
    } else {
        (b.to_string(), a.to_string())
    }
}

pub fn community_context_lines(community: &Community, relations: &[Relation]) -> Vec<String> {
    let mut lines = Vec::new();
    for relation in relations {
        if !community.relation_ids.contains(&relation.id) {
            continue;
        }
        lines.push(format!(
            "{} --{:?}--> {}",
            relation.from_id.to_sql(),
            relation.kind,
            relation.to_id.to_sql()
        ));
    }
    lines
}
