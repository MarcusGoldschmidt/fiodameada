use std::collections::HashMap;

use meada_core::{CreateCaseInput, CreateValueInput, EntityCandidate, EntityType};
use meada_db::{cases, connect, entities, DbConfig, DB};
use meada_graph::resolve_entity;
use surrealdb::types::RecordId;

async fn test_db() -> DB {
    connect(&DbConfig::memory()).await.unwrap()
}

async fn create_test_case(db: &DB) -> RecordId {
    cases::create_case(
        db,
        CreateCaseInput {
            name: "resolution-test".to_string(),
            description: None,
            metadata: serde_json::json!({}),
        },
    )
    .await
    .unwrap()
    .id
}

#[tokio::test]
async fn resolve_value_reuses_existing_by_metadata_raw() {
    let db = test_db().await;
    let case_id = create_test_case(&db).await;

    let existing = entities::create_value(
        &db,
        CreateValueInput {
            case_id: case_id.clone(),
            amount: 1000.0,
            currency: "BRL".to_string(),
            date: None,
            metadata: serde_json::json!({ "raw": "R$ 1.000,00" }),
        },
    )
    .await
    .unwrap();

    let candidate = EntityCandidate {
        entity_type: EntityType::Value,
        name: "R$ 1.000,00".to_string(),
        identifiers: HashMap::from([("raw".to_string(), "R$ 1.000,00".to_string())]),
        span: None,
        confidence: Some(0.9),
    };

    let resolved = resolve_entity(&db, &case_id, &candidate).await.unwrap();
    assert_eq!(resolved, existing.id);
}

#[tokio::test]
async fn resolve_value_with_empty_identifiers_uses_name_as_raw() {
    let db = test_db().await;
    let case_id = create_test_case(&db).await;

    let timestamp = "2023:07:25 16:04:19";

    let first = resolve_entity(
        &db,
        &case_id,
        &EntityCandidate {
            entity_type: EntityType::Value,
            name: timestamp.to_string(),
            identifiers: HashMap::new(),
            span: None,
            confidence: Some(0.7),
        },
    )
    .await
    .unwrap();

    let second = resolve_entity(
        &db,
        &case_id,
        &EntityCandidate {
            entity_type: EntityType::Value,
            name: timestamp.to_string(),
            identifiers: HashMap::new(),
            span: None,
            confidence: Some(0.7),
        },
    )
    .await
    .unwrap();

    assert_eq!(first, second, "expected dedup by name fallback as metadata.raw");
}

#[tokio::test]
async fn find_entity_by_normalized_name_returns_none_for_value_table() {
    let db = test_db().await;
    let case_id = create_test_case(&db).await;

    entities::create_value(
        &db,
        CreateValueInput {
            case_id: case_id.clone(),
            amount: 500.0,
            currency: "BRL".to_string(),
            date: None,
            metadata: serde_json::json!({ "raw": "R$ 500,00" }),
        },
    )
    .await
    .unwrap();

    let result = entities::find_entity_by_normalized_name(&db, &case_id, "value", "R$ 500,00")
        .await
        .unwrap();

    assert!(result.is_none());
}
