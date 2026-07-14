#[cfg(test)]
mod tests {
    use meada_core::{EntityType, ExtractionHints, GraphExtractionConfig};

    use crate::extraction::{ExtractionProvider, MockExtractionProvider};

    fn hints() -> ExtractionHints {
        ExtractionHints {
            case_id: "case:1".to_string(),
            evidence_id: "evidence:1".to_string(),
            artifact_id: Some("artifact:1".to_string()),
        }
    }

    #[tokio::test]
    async fn mock_extracts_email_person() {
        let provider = MockExtractionProvider::new(GraphExtractionConfig::default());
        let text = "Contact alice@example.com for details.";
        let result = provider.extract_entities(text, &hints()).await.unwrap();
        assert_eq!(result.entities.len(), 1);
        assert_eq!(result.entities[0].entity_type, EntityType::Person);
        assert_eq!(
            result.entities[0].identifiers.get("email").map(String::as_str),
            Some("alice@example.com")
        );
    }

    #[tokio::test]
    async fn mock_extracts_relations_for_two_entities() {
        let provider = MockExtractionProvider::new(GraphExtractionConfig::default());
        let entities = vec![
            meada_core::ResolvedEntity {
                ref_id: "0".to_string(),
                entity_id: surrealdb::types::RecordId::new("person", "a"),
                entity_type: EntityType::Person,
                display_name: "Alice".to_string(),
            },
            meada_core::ResolvedEntity {
                ref_id: "1".to_string(),
                entity_id: surrealdb::types::RecordId::new("company", "b"),
                entity_type: EntityType::Company,
                display_name: "Acme".to_string(),
            },
        ];
        let text = "Alice works at Acme on project X.";
        let result = provider
            .extract_relations(text, &entities, &hints())
            .await
            .unwrap();
        assert_eq!(result.relations.len(), 1);
        assert_eq!(result.relations[0].from_ref, "0");
        assert_eq!(result.relations[0].to_ref, "1");
    }
}
