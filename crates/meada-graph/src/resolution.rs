use meada_core::{
    CreateCompanyInput, CreateOrganizationInput, CreatePersonInput, EntityCandidate, EntityType,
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

    if let Some(cnpj) = candidate.identifiers.get("cnpj") {
        if candidate.entity_type == EntityType::Company {
            if let Some(company) = entities::find_company_by_cnpj(db, case_id, cnpj).await? {
                return Ok(company.id);
            }
        }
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
        other => anyhow::bail!("entity type {:?} creation not implemented yet", other),
    }
}

pub fn normalize_name(name: &str) -> String {
    name.trim().to_ascii_lowercase()
}
