use meada_core::{
    CreateCompanyInput, CreateDocumentInput, CreateLocationInput, CreateOrganizationInput,
    CreatePersonInput, CreateValueInput, DocumentType, EntityCandidate, EntityType,
};
use meada_db::{DB, entities};
use surrealdb::types::RecordId;

pub async fn resolve_entity(
    db: &DB,
    case_id: &RecordId,
    candidate: &EntityCandidate,
) -> anyhow::Result<RecordId> {
    if let Some(email) = candidate.identifiers.get("email") {
        if candidate.entity_type == EntityType::Person {
            if let Some(person) = entities::find_person_by_email(db, case_id, email).await? {
                return Ok(person.id);
            }
        }
    }

    if let Some(cpf) = candidate.identifiers.get("cpf") {
        if candidate.entity_type == EntityType::Person {
            if let Some(person) = entities::find_person_by_cpf(db, case_id, cpf).await? {
                return Ok(person.id);
            }
        }
    }

    if let Some(cnpj) = candidate.identifiers.get("cnpj") {
        if candidate.entity_type == EntityType::Company {
            if let Some(company) = entities::find_company_by_cnpj(db, case_id, cnpj).await? {
                return Ok(company.id);
            }
        }
    }

    if let Some(source_key) = candidate.identifiers.get("source_key") {
        if candidate.entity_type == EntityType::Document {
            if let Some(document) =
                entities::find_document_by_source_key(db, case_id, source_key).await?
            {
                return Ok(document.id);
            }
        }
    }

    if let Some(cep) = candidate.identifiers.get("cep") {
        if candidate.entity_type == EntityType::Location {
            if let Some(location) = entities::find_location_by_cep(db, case_id, cep).await? {
                return Ok(location.id);
            }
        }
    }

    if candidate.entity_type == EntityType::Value {
        return resolve_value_entity(db, case_id, candidate).await;
    }

    if let Some(existing) = entities::find_entity_by_normalized_name(
        db,
        case_id,
        candidate.entity_type.table(),
        &candidate.name,
    )
    .await?
    {
        return Ok(existing);
    }

    create_entity(db, case_id, candidate).await
}

async fn resolve_value_entity(
    db: &DB,
    case_id: &RecordId,
    candidate: &EntityCandidate,
) -> anyhow::Result<RecordId> {
    let raw = candidate
        .identifiers
        .get("raw")
        .map(String::as_str)
        .or_else(|| {
            if candidate.name.is_empty() {
                None
            } else {
                Some(candidate.name.as_str())
            }
        });

    if let Some(raw) = raw {
        if let Some(existing) = entities::find_value_by_metadata_raw(db, case_id, raw).await? {
            return Ok(existing);
        }
    }

    let amount = candidate
        .identifiers
        .get("amount")
        .and_then(|value| value.parse::<f64>().ok());
    let currency = candidate.identifiers.get("currency").map(String::as_str);
    if let (Some(amount), Some(currency)) = (amount, currency) {
        if let Some(existing) =
            entities::find_value_by_amount_currency(db, case_id, amount, currency).await?
        {
            return Ok(existing);
        }
    }

    create_entity(db, case_id, candidate).await
}

async fn create_entity(
    db: &DB,
    case_id: &RecordId,
    candidate: &EntityCandidate,
) -> anyhow::Result<RecordId> {
    match candidate.entity_type {
        EntityType::Person => {
            let person = entities::create_person(
                db,
                CreatePersonInput {
                    case_id: case_id.clone(),
                    name: candidate.name.clone(),
                    aliases: Vec::new(),
                    identifiers: serde_json::json!(candidate.identifiers),
                    metadata: serde_json::json!({ "source": "graph_extraction" }),
                },
            )
            .await?;
            Ok(person.id)
        }
        EntityType::Company => {
            let company = entities::create_company(
                db,
                CreateCompanyInput {
                    case_id: case_id.clone(),
                    name: candidate.name.clone(),
                    aliases: Vec::new(),
                    cnpj: candidate.identifiers.get("cnpj").cloned(),
                    metadata: serde_json::json!({ "source": "graph_extraction" }),
                },
            )
            .await?;
            Ok(company.id)
        }
        EntityType::Organization => {
            let organization = entities::create_organization(
                db,
                CreateOrganizationInput {
                    case_id: case_id.clone(),
                    name: candidate.name.clone(),
                    kind: candidate
                        .identifiers
                        .get("kind")
                        .cloned()
                        .unwrap_or_else(|| "unknown".to_string()),
                    metadata: serde_json::json!({ "source": "graph_extraction" }),
                },
            )
            .await?;
            Ok(organization.id)
        }
        EntityType::Document => {
            let source_key = candidate
                .identifiers
                .get("source_key")
                .cloned()
                .unwrap_or_else(|| candidate.name.clone());
            let document = entities::create_document(
                db,
                CreateDocumentInput {
                    case_id: case_id.clone(),
                    title: candidate.name.clone(),
                    doc_type: DocumentType::Report,
                    date: None,
                    parties: Vec::new(),
                    signed_at: None,
                    extra: serde_json::json!({}),
                    metadata: serde_json::json!({
                        "source": "static_extraction",
                        "source_key": source_key,
                    }),
                },
            )
            .await?;
            Ok(document.id)
        }
        EntityType::Location => {
            let location = entities::create_location(
                db,
                CreateLocationInput {
                    case_id: case_id.clone(),
                    name: candidate.name.clone(),
                    geo: candidate.identifiers.get("geo").map(|value| {
                        serde_json::json!({ "label": value })
                    }),
                    metadata: serde_json::json!({
                        "source": "static_extraction",
                        "cep": candidate.identifiers.get("cep"),
                    }),
                },
            )
            .await?;
            Ok(location.id)
        }
        EntityType::Value => {
            let amount = candidate
                .identifiers
                .get("amount")
                .and_then(|value| value.parse::<f64>().ok())
                .unwrap_or(0.0);
            let currency = candidate
                .identifiers
                .get("currency")
                .cloned()
                .unwrap_or_else(|| "BRL".to_string());
            let raw = candidate
                .identifiers
                .get("raw")
                .cloned()
                .unwrap_or_else(|| candidate.name.clone());
            let value = entities::create_value(
                db,
                CreateValueInput {
                    case_id: case_id.clone(),
                    amount,
                    currency,
                    date: None,
                    metadata: serde_json::json!({
                        "source": "static_extraction",
                        "raw": raw,
                    }),
                },
            )
            .await?;
            Ok(value.id)
        }
        other => anyhow::bail!("entity type {:?} creation not implemented yet", other),
    }
}

pub fn normalize_name(name: &str) -> String {
    name.trim().to_ascii_lowercase()
}
