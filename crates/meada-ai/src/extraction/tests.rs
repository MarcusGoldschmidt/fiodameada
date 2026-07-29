#[cfg(test)]
mod tests {
    use meada_core::{EntityType, ExtractionHints, GraphExtractionConfig, LlmCallDraft, LlmResult};
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use crate::extraction::{
        ExtractionProvider, MockExtractionProvider, OllamaExtractionProvider,
    };

    fn hints() -> ExtractionHints {
        ExtractionHints {
            case_id: "case:1".to_string(),
            evidence_id: "evidence:1".to_string(),
            artifact_id: Some("artifact:1".to_string()),
            static_entities_summary: None,
            static_relations_summary: None,
        }
    }

    fn ollama_provider(base_url: String) -> OllamaExtractionProvider {
        OllamaExtractionProvider::new(GraphExtractionConfig {
            provider: "ollama".to_string(),
            base_url,
            model: "test-model".to_string(),
            ..GraphExtractionConfig::default()
        })
    }

    #[tokio::test]
    async fn mock_extracts_email_person() {
        let provider = MockExtractionProvider::new(GraphExtractionConfig::default());
        let text = "Contact alice@example.com for details.";
        let result = provider.extract_entities(text, &hints()).await.unwrap();
        let entities = result.value.unwrap();
        assert_eq!(entities.entities.len(), 1);
        assert_eq!(entities.entities[0].entity_type, EntityType::Person);
        assert_eq!(
            entities.entities[0].identifiers.get("email").map(String::as_str),
            Some("alice@example.com")
        );
        assert!(result.call.is_some());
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
        let relations = result.value.unwrap();
        assert_eq!(relations.relations.len(), 1);
        assert_eq!(relations.relations[0].from_ref, "0");
        assert_eq!(relations.relations[0].to_ref, "1");
        assert!(result.call.is_some());
    }

    #[test]
    fn llm_result_err_with_call_preserves_draft() {
        let draft = LlmCallDraft {
            provider: "ollama".to_string(),
            model: "test".to_string(),
            temperature: None,
            prompt: "prompt".to_string(),
            raw_response: "{}".to_string(),
            parsed_output: serde_json::json!({}),
            duration_ms: 1,
        };
        let result: LlmResult<()> =
            LlmResult::err(anyhow::anyhow!("invalid entity JSON"), Some(draft.clone()));
        assert_eq!(result.call.as_ref().unwrap().prompt, draft.prompt);
        assert!(result.value.is_err());
    }

    #[tokio::test]
    async fn ollama_transport_failure_preserves_error_draft() {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/api/generate"))
            .respond_with(ResponseTemplate::new(500).set_body_string("internal error"))
            .mount(&server)
            .await;

        let provider = ollama_provider(server.uri());
        let result = provider
            .extract_entities("Contact alice@example.com", &hints())
            .await
            .unwrap();

        assert!(result.value.is_err());
        let call = result.call.expect("transport failure should retain draft");
        assert_eq!(call.provider, "ollama");
        assert_eq!(call.model, "test-model");
        assert!(call.prompt.contains("alice@example.com"));
        assert!(call.raw_response.is_empty());
        assert_eq!(call.parsed_output, serde_json::json!({}));
    }

    #[tokio::test]
    async fn ollama_invalid_entity_json_preserves_draft_with_raw_response() {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/api/generate"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "response": r#"{"entities":[{"entity_type":"person"}]}"#
            })))
            .mount(&server)
            .await;

        let provider = ollama_provider(server.uri());
        let result = provider
            .extract_entities("Contact alice@example.com", &hints())
            .await
            .unwrap();

        assert!(result.value.is_err());
        let call = result.call.expect("parse failure should retain draft");
        assert!(call.raw_response.contains("entities"));
        assert!(
            result
                .value
                .as_ref()
                .err()
                .unwrap()
                .to_string()
                .contains("invalid entity JSON")
        );
    }
}
