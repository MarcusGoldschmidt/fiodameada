use meada_core::{ContentHash, CreateEvidenceInput, Evidence};
use meada_extractor::EvidenceInput;
use meada_loader::Item;
use surrealdb::types::{RecordId, RecordIdKey, ToSql};

pub fn item_to_create_evidence_input(
    case_id: surrealdb::types::RecordId,
    source_id: surrealdb::types::RecordId,
    item: &Item,
    hash: ContentHash,
    storage_key: Option<String>,
    local_path: Option<String>,
) -> CreateEvidenceInput {
    CreateEvidenceInput {
        case_id,
        parent_evidence_id: None,
        source_id,
        source_key: item.source_key.clone(),
        hash,
        storage: storage_key.map(|key| meada_core::StorageRef {
            key,
            size: item.size,
            content_type: item.content_type.clone(),
        }),
        local_path,
        mime_type: item.content_type.clone(),
        size: item.size,
        properties: item.properties.clone(),
        collected_at: item.collected_at,
        body_text: None,
    }
}

pub fn derived_to_create_evidence_input(
    case_id: RecordId,
    source_id: RecordId,
    parent_evidence_id: RecordId,
    derived: &meada_extractor::DerivedEvidence,
    hash: ContentHash,
    storage_key: Option<String>,
) -> CreateEvidenceInput {
    CreateEvidenceInput {
        case_id,
        parent_evidence_id: Some(parent_evidence_id),
        source_id,
        source_key: derived.source_key.clone(),
        hash,
        storage: storage_key.map(|key| meada_core::StorageRef {
            key,
            size: derived.size,
            content_type: derived.content_type.clone(),
        }),
        mime_type: derived.content_type.clone(),
        local_path: None,
        size: derived.size,
        properties: derived.properties.clone(),
        collected_at: derived.collected_at,
        body_text: None,
    }
}

pub fn item_content_bytes(item: &Item) -> anyhow::Result<Vec<u8>> {
    match &item.content {
        meada_loader::ItemContent::Inline { data } => Ok(data.to_vec()),
        meada_loader::ItemContent::StoredTemp { path } => {
            let bytes = std::fs::read(path)?;
            Ok(bytes)
        }
        meada_loader::ItemContent::Referenced { path } => {
            let bytes = std::fs::read(path)?;
            Ok(bytes)
        }
    }
}

pub fn hash_item_content(item: &Item) -> anyhow::Result<ContentHash> {
    Ok(ContentHash::from_bytes(&item_content_bytes(item)?))
}

pub fn create_evidence_input_from_item(
    case_id: RecordId,
    source_id: RecordId,
    item: &Item,
    storage_key: Option<String>,
) -> anyhow::Result<CreateEvidenceInput> {
    let hash = hash_item_content(item)?;
    Ok(item_to_create_evidence_input(
        case_id,
        source_id,
        item,
        hash,
        storage_key,
        None,
    ))
}

pub fn evidence_to_extractor_input(evidence: &Evidence) -> EvidenceInput {
    EvidenceInput {
        evidence_id: record_id_to_string(&evidence.id),
        source_key: evidence.source_key.clone(),
        mime_type: evidence.mime_type.clone(),
        size: evidence.size,
        properties: evidence.properties.clone(),
        storage_key: evidence.storage_key.clone(),
        storage_size: evidence.storage_size,
        storage_content_type: evidence.storage_content_type.clone(),
        local_path: evidence.local_path.clone(),
    }
}

fn record_id_to_string(id: &RecordId) -> String {
    let key = match &id.key {
        RecordIdKey::String(s) => s.clone(),
        RecordIdKey::Uuid(u) => u.to_string(),
        RecordIdKey::Number(n) => n.to_string(),
        _ => return id.to_sql(),
    };
    format!("{}:{}", id.table, key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;
    use meada_loader::{ItemContent, ItemGroup};

    #[test]
    fn item_to_evidence_maps_properties() {
        let item = Item {
            id: "1".to_string(),
            item_group: ItemGroup::new("FILES"),
            source_key: "file.txt".to_string(),
            content_type: Some("text/plain".to_string()),
            size: 5,
            content: ItemContent::Inline {
                data: Bytes::from_static(b"hello"),
            },
            properties: serde_json::json!({ "kind": "file" }),
            collected_at: chrono::Utc::now(),
        };

        let hash = ContentHash::from_bytes(b"hello");
        let input = item_to_create_evidence_input(
            surrealdb::types::RecordId::new("case", "abc"),
            surrealdb::types::RecordId::new("source", "abc"),
            &item,
            hash.clone(),
            Some("storage/key".to_string()),
            None,
        );

        assert_eq!(input.source_key, "file.txt");
        assert_eq!(input.hash, hash);
        assert_eq!(input.properties["kind"], "file");
    }
}
