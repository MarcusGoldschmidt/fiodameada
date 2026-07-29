use crate::case_validate::{ensure_case_exists, ensure_record_belongs_to_case};
use crate::DB;
use crate::query::{take_one, take_option, take_vec};
use anyhow::Context;
use meada_core::{
    Company, CreateCompanyInput, CreateDocumentInput, CreateEventInput, CreateLocationInput,
    CreateMentionInput, CreateOrganizationInput, CreatePersonInput, CreateRelationInput,
    CreateRoleInput, CreateValueInput, Document, Event, ListRelationsFilter, Location, Mention,
    Organization, Person, Relation, RelationKind, Role, UpdateDocumentInput,
    UpdateRelationInput, Value,
};
use surrealdb::types::{RecordId, SurrealValue, ToSql, object};
use uuid::Uuid;

#[tracing::instrument(skip(db, input))]
pub async fn create_person(db: &DB, input: CreatePersonInput) -> anyhow::Result<Person> {
    ensure_case_exists(db, &input.case_id).await?;
    let id = RecordId::new("person", Uuid::new_v4().to_string());
    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                name = $name,
                aliases = $aliases,
                identifiers = $identifiers,
                metadata = $metadata,
                created_at = time::now(),
                updated_at = time::now()",
        )
        .bind(object! {
            id: id.clone(),
            case_id: input.case_id,
            name: input.name,
            aliases: input.aliases,
            identifiers: input.identifiers,
            metadata: input.metadata,
        })
        .await
        .context("failed to create person")?;
    take_one(&mut response, "person creation returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn create_company(db: &DB, input: CreateCompanyInput) -> anyhow::Result<Company> {
    ensure_case_exists(db, &input.case_id).await?;
    let id = RecordId::new("company", Uuid::new_v4().to_string());
    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                name = $name,
                aliases = $aliases,
                cnpj = $cnpj,
                metadata = $metadata,
                created_at = time::now(),
                updated_at = time::now()",
        )
        .bind(object! {
            id: id.clone(),
            case_id: input.case_id,
            name: input.name,
            aliases: input.aliases,
            cnpj: input.cnpj,
            metadata: input.metadata,
        })
        .await
        .context("failed to create company")?;
    take_one(&mut response, "company creation returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn create_organization(
    db: &DB,
    input: CreateOrganizationInput,
) -> anyhow::Result<Organization> {
    ensure_case_exists(db, &input.case_id).await?;
    let id = RecordId::new("organization", Uuid::new_v4().to_string());
    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                name = $name,
                kind = $kind,
                metadata = $metadata,
                created_at = time::now(),
                updated_at = time::now()",
        )
        .bind(object! {
            id: id.clone(),
            case_id: input.case_id,
            name: input.name,
            kind: input.kind,
            metadata: input.metadata,
        })
        .await
        .context("failed to create organization")?;
    take_one(&mut response, "organization creation returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn create_document(db: &DB, input: CreateDocumentInput) -> anyhow::Result<Document> {
    ensure_case_exists(db, &input.case_id).await?;
    for party_id in &input.parties {
        ensure_record_belongs_to_case(db, party_id, &input.case_id).await?;
    }
    let id = RecordId::new("document", Uuid::new_v4().to_string());
    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                title = $title,
                doc_type = $doc_type,
                date = $date,
                parties = $parties,
                signed_at = $signed_at,
                extra = $extra,
                metadata = $metadata,
                created_at = time::now(),
                updated_at = time::now()",
        )
        .bind(object! {
            id: id.clone(),
            case_id: input.case_id,
            title: input.title,
            doc_type: input.doc_type,
            date: input.date,
            parties: input.parties,
            signed_at: input.signed_at,
            extra: input.extra,
            metadata: input.metadata,
        })
        .await
        .context("failed to create document")?;
    take_one(&mut response, "document creation returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn update_document(
    db: &DB,
    id: &RecordId,
    input: UpdateDocumentInput,
) -> anyhow::Result<Document> {
    let mut response = db
        .query(
            "UPDATE $id SET
                title = IF $title != NONE THEN $title ELSE title END,
                doc_type = IF $doc_type != NONE THEN $doc_type ELSE doc_type END,
                date = IF $date != NONE THEN $date ELSE date END,
                parties = IF $parties != NONE THEN $parties ELSE parties END,
                signed_at = IF $signed_at != NONE THEN $signed_at ELSE signed_at END,
                extra = IF $extra != NONE THEN $extra ELSE extra END,
                metadata = IF $metadata != NONE THEN $metadata ELSE metadata END,
                updated_at = time::now()
            RETURN AFTER",
        )
        .bind(object! {
            id: id.clone(),
            title: input.title,
            doc_type: input.doc_type,
            date: input.date,
            parties: input.parties,
            signed_at: input.signed_at,
            extra: input.extra,
            metadata: input.metadata,
        })
        .await
        .context("failed to update document")?;
    take_one(&mut response, "document update returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn create_event(db: &DB, input: CreateEventInput) -> anyhow::Result<Event> {
    ensure_case_exists(db, &input.case_id).await?;
    let id = RecordId::new("event", Uuid::new_v4().to_string());
    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                title = $title,
                occurred_at = $occurred_at,
                metadata = $metadata,
                created_at = time::now(),
                updated_at = time::now()",
        )
        .bind(object! {
            id: id.clone(),
            case_id: input.case_id,
            title: input.title,
            occurred_at: input.occurred_at,
            metadata: input.metadata,
        })
        .await
        .context("failed to create event")?;
    take_one(&mut response, "event creation returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn create_role(db: &DB, input: CreateRoleInput) -> anyhow::Result<Role> {
    ensure_case_exists(db, &input.case_id).await?;
    let id = RecordId::new("role", Uuid::new_v4().to_string());
    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                title = $title,
                metadata = $metadata,
                created_at = time::now(),
                updated_at = time::now()",
        )
        .bind(object! {
            id: id.clone(),
            case_id: input.case_id,
            title: input.title,
            metadata: input.metadata,
        })
        .await
        .context("failed to create role")?;
    take_one(&mut response, "role creation returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn create_location(db: &DB, input: CreateLocationInput) -> anyhow::Result<Location> {
    ensure_case_exists(db, &input.case_id).await?;
    let id = RecordId::new("location", Uuid::new_v4().to_string());
    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                name = $name,
                geo = $geo,
                metadata = $metadata,
                created_at = time::now(),
                updated_at = time::now()",
        )
        .bind(object! {
            id: id.clone(),
            case_id: input.case_id,
            name: input.name,
            geo: input.geo,
            metadata: input.metadata,
        })
        .await
        .context("failed to create location")?;
    take_one(&mut response, "location creation returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn create_value(db: &DB, input: CreateValueInput) -> anyhow::Result<Value> {
    ensure_case_exists(db, &input.case_id).await?;
    let id = RecordId::new("value", Uuid::new_v4().to_string());
    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                amount = $amount,
                currency = $currency,
                date = $date,
                metadata = $metadata,
                created_at = time::now(),
                updated_at = time::now()",
        )
        .bind(object! {
            id: id.clone(),
            case_id: input.case_id,
            amount: input.amount,
            currency: input.currency,
            date: input.date,
            metadata: input.metadata,
        })
        .await
        .context("failed to create value")?;
    take_one(&mut response, "value creation returned no record")
}

#[tracing::instrument(skip(db))]
pub async fn get_entity<T: SurrealValue>(
    db: &DB,
    id: &RecordId,
) -> anyhow::Result<Option<T>> {
    let mut response = db
        .query("SELECT * FROM $id")
        .bind(object! { id: id.clone() })
        .await
        .context("failed to fetch entity")?;
    take_option(&mut response)
}

#[tracing::instrument(skip(db, input))]
pub async fn create_mention(db: &DB, input: CreateMentionInput) -> anyhow::Result<Mention> {
    ensure_case_exists(db, &input.case_id).await?;
    ensure_record_belongs_to_case(db, &input.entity_id, &input.case_id).await?;
    if let Some(evidence_id) = &input.evidence_id {
        ensure_record_belongs_to_case(db, evidence_id, &input.case_id).await?;
    }
    if let Some(artifact_id) = &input.artifact_id {
        ensure_record_belongs_to_case(db, artifact_id, &input.case_id).await?;
    }
    let root_evidence_id = if let Some(evidence_id) = &input.evidence_id {
        let evidence = crate::evidences::get_evidence(db, evidence_id)
            .await?
            .context("evidence not found")?;
        evidence.root_evidence_id
    } else {
        None
    };
    let id = RecordId::new("mention", Uuid::new_v4().to_string());
    let span_start = input.span.as_ref().map(|span| span.start as i64);
    let span_end = input.span.as_ref().map(|span| span.end as i64);
    let span_text = input.span.as_ref().map(|span| span.text.clone());
    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                entity_id = $entity_id,
                evidence_id = $evidence_id,
                root_evidence_id = $root_evidence_id,
                artifact_id = $artifact_id,
                span_start = $span_start,
                span_end = $span_end,
                span_text = $span_text,
                confidence = $confidence,
                extractor = $extractor,
                created_at = time::now()",
        )
        .bind(object! {
            id: id.clone(),
            case_id: input.case_id,
            entity_id: input.entity_id,
            evidence_id: input.evidence_id,
            root_evidence_id: root_evidence_id,
            artifact_id: input.artifact_id,
            span_start: span_start,
            span_end: span_end,
            span_text: span_text,
            confidence: input.confidence,
            extractor: input.extractor,
        })
        .await
        .context("failed to create mention")?;
    take_one(&mut response, "mention creation returned no record")
}

#[tracing::instrument(skip(db))]
pub async fn get_mention(db: &DB, id: &RecordId) -> anyhow::Result<Option<Mention>> {
    let mut response = db
        .query("SELECT * FROM $id")
        .bind(object! { id: id.clone() })
        .await
        .context("failed to fetch mention")?;
    take_option(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn list_mentions_by_evidence(
    db: &DB,
    evidence_id: &RecordId,
) -> anyhow::Result<Vec<Mention>> {
    let mut response = db
        .query("SELECT * FROM mention WHERE evidence_id = $evidence_id")
        .bind(object! { evidence_id: evidence_id.clone() })
        .await
        .context("failed to list mentions by evidence")?;

    take_vec(&mut response)
}

#[tracing::instrument(skip(db, input))]
pub async fn create_relation(db: &DB, input: CreateRelationInput) -> anyhow::Result<Relation> {
    ensure_case_exists(db, &input.case_id).await?;
    ensure_record_belongs_to_case(db, &input.from_id, &input.case_id).await?;
    ensure_record_belongs_to_case(db, &input.to_id, &input.case_id).await?;
    for evidence_id in &input.evidence_ids {
        ensure_record_belongs_to_case(db, evidence_id, &input.case_id).await?;
    }
    for mention_id in &input.mention_ids {
        ensure_record_belongs_to_case(db, mention_id, &input.case_id).await?;
    }
    let id = RecordId::new("relation", Uuid::new_v4().to_string());
    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                kind = $kind,
                from_id = $from_id,
                to_id = $to_id,
                evidence_ids = $evidence_ids,
                mention_ids = $mention_ids,
                confidence = $confidence,
                review_status = $review_status,
                justification = $justification,
                metadata = $metadata,
                created_at = time::now(),
                updated_at = time::now()",
        )
        .bind(object! {
            id: id.clone(),
            case_id: input.case_id,
            kind: input.kind,
            from_id: input.from_id,
            to_id: input.to_id,
            evidence_ids: input.evidence_ids,
            mention_ids: input.mention_ids,
            confidence: input.confidence,
            review_status: input.review_status,
            justification: input.justification,
            metadata: input.metadata,
        })
        .await
        .context("failed to create relation")?;
    take_one(&mut response, "relation creation returned no record")
}

#[tracing::instrument(skip(db, input))]
pub async fn update_relation(
    db: &DB,
    id: &RecordId,
    input: UpdateRelationInput,
) -> anyhow::Result<Relation> {
    let mut response = db
        .query(
            "UPDATE $id SET
                review_status = IF $review_status != NONE THEN $review_status ELSE review_status END,
                justification = IF $justification != NONE THEN $justification ELSE justification END,
                metadata = IF $metadata != NONE THEN $metadata ELSE metadata END,
                updated_at = time::now()
            RETURN AFTER",
        )
        .bind(object! {
            id: id.clone(),
            review_status: input.review_status,
            justification: input.justification,
            metadata: input.metadata,
        })
        .await
        .context("failed to update relation")?;
    take_one(&mut response, "relation update returned no record")
}

#[tracing::instrument(skip(db))]
pub async fn get_relation(db: &DB, id: &RecordId) -> anyhow::Result<Option<Relation>> {
    let mut response = db
        .query("SELECT * FROM $id")
        .bind(object! { id: id.clone() })
        .await
        .context("failed to fetch relation")?;
    take_option(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn list_relations_by_case(
    db: &DB,
    case_id: &RecordId,
    filter: &ListRelationsFilter,
) -> anyhow::Result<Vec<Relation>> {
    let mut response = db
        .query(
            "SELECT * FROM relation
            WHERE case_id = $case_id
            AND IF $kind != NONE THEN kind = $kind ELSE true END
            AND IF $review_status != NONE THEN review_status = $review_status ELSE true END",
        )
        .bind(object! {
            case_id: case_id.clone(),
            kind: filter.kind.clone(),
            review_status: filter.review_status.clone(),
        })
        .await
        .context("failed to list relations by case")?;
    take_vec(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn list_relations_by_evidence(
    db: &DB,
    evidence_id: &RecordId,
) -> anyhow::Result<Vec<Relation>> {
    let mut response = db
        .query(
            "SELECT * FROM relation
            WHERE $evidence_id IN evidence_ids
            ORDER BY created_at ASC",
        )
        .bind(object! { evidence_id: evidence_id.clone() })
        .await
        .context("failed to list relations by evidence")?;
    take_vec(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn list_relations_for_entity(
    db: &DB,
    entity_id: &RecordId,
) -> anyhow::Result<Vec<Relation>> {
    let mut response = db
        .query("SELECT * FROM relation WHERE from_id = $entity_id OR to_id = $entity_id")
        .bind(object! { entity_id: entity_id.clone() })
        .await
        .context("failed to list relations for entity")?;
    take_vec(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn list_mentions_by_entity(
    db: &DB,
    entity_id: &RecordId,
) -> anyhow::Result<Vec<Mention>> {
    let mut response = db
        .query("SELECT * FROM mention WHERE entity_id = $entity_id")
        .bind(object! { entity_id: entity_id.clone() })
        .await
        .context("failed to list mentions by entity")?;
    take_vec(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn find_person_by_email(
    db: &DB,
    case_id: &RecordId,
    email: &str,
) -> anyhow::Result<Option<Person>> {
    let mut response = db
        .query(
            "SELECT * FROM person
            WHERE case_id = $case_id AND identifiers.email = $email
            LIMIT 1",
        )
        .bind(object! {
            case_id: case_id.clone(),
            email: email.to_string(),
        })
        .await
        .context("failed to find person by email")?;
    take_option(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn find_company_by_cnpj(
    db: &DB,
    case_id: &RecordId,
    cnpj: &str,
) -> anyhow::Result<Option<Company>> {
    let mut response = db
        .query(
            "SELECT * FROM company WHERE case_id = $case_id AND cnpj = $cnpj LIMIT 1",
        )
        .bind(object! {
            case_id: case_id.clone(),
            cnpj: cnpj.to_string(),
        })
        .await
        .context("failed to find company by cnpj")?;
    take_option(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn find_person_by_cpf(
    db: &DB,
    case_id: &RecordId,
    cpf: &str,
) -> anyhow::Result<Option<Person>> {
    let mut response = db
        .query(
            "SELECT * FROM person
            WHERE case_id = $case_id AND identifiers.cpf = $cpf
            LIMIT 1",
        )
        .bind(object! {
            case_id: case_id.clone(),
            cpf: cpf.to_string(),
        })
        .await
        .context("failed to find person by cpf")?;
    take_option(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn find_document_by_source_key(
    db: &DB,
    case_id: &RecordId,
    source_key: &str,
) -> anyhow::Result<Option<Document>> {
    let mut response = db
        .query(
            "SELECT * FROM document
            WHERE case_id = $case_id AND metadata.source_key = $source_key
            LIMIT 1",
        )
        .bind(object! {
            case_id: case_id.clone(),
            source_key: source_key.to_string(),
        })
        .await
        .context("failed to find document by source key")?;
    take_option(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn find_location_by_cep(
    db: &DB,
    case_id: &RecordId,
    cep: &str,
) -> anyhow::Result<Option<Location>> {
    let mut response = db
        .query(
            "SELECT * FROM location
            WHERE case_id = $case_id AND metadata.cep = $cep
            LIMIT 1",
        )
        .bind(object! {
            case_id: case_id.clone(),
            cep: cep.to_string(),
        })
        .await
        .context("failed to find location by cep")?;
    take_option(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn find_value_by_metadata_raw(
    db: &DB,
    case_id: &RecordId,
    raw: &str,
) -> anyhow::Result<Option<RecordId>> {
    let mut response = db
        .query(
            "SELECT id FROM value
            WHERE case_id = $case_id AND metadata.raw = $raw
            LIMIT 1",
        )
        .bind(object! {
            case_id: case_id.clone(),
            raw: raw.to_string(),
        })
        .await
        .context("failed to find value by metadata.raw")?;

    #[derive(SurrealValue, Debug)]
    struct IdRow {
        id: RecordId,
    }

    let rows: Vec<IdRow> = take_vec(&mut response)?;
    Ok(rows.into_iter().next().map(|row| row.id))
}

#[tracing::instrument(skip(db))]
pub async fn find_value_by_amount_currency(
    db: &DB,
    case_id: &RecordId,
    amount: f64,
    currency: &str,
) -> anyhow::Result<Option<RecordId>> {
    let mut response = db
        .query(
            "SELECT id FROM value
            WHERE case_id = $case_id AND amount = $amount AND currency = $currency
            LIMIT 1",
        )
        .bind(object! {
            case_id: case_id.clone(),
            amount: amount,
            currency: currency.to_string(),
        })
        .await
        .context("failed to find value by amount and currency")?;

    #[derive(SurrealValue, Debug)]
    struct IdRow {
        id: RecordId,
    }

    let rows: Vec<IdRow> = take_vec(&mut response)?;
    Ok(rows.into_iter().next().map(|row| row.id))
}

#[tracing::instrument(skip(db))]
pub async fn find_entity_by_normalized_name(
    db: &DB,
    case_id: &RecordId,
    table: &str,
    name: &str,
) -> anyhow::Result<Option<RecordId>> {
    let Some(name_field) = name_field_for_table(table) else {
        return Ok(None);
    };
    let normalized = normalize_name(name);
    let query = format!(
        "SELECT id FROM {table}
        WHERE case_id = $case_id AND string::lowercase({name_field}) = $normalized
        LIMIT 1"
    );
    let mut response = db
        .query(query)
        .bind(object! {
            case_id: case_id.clone(),
            normalized: normalized,
        })
        .await
        .with_context(|| format!("failed to find entity in {table}"))?;

    #[derive(SurrealValue, Debug)]
    struct IdRow {
        id: RecordId,
    }

    let rows: Vec<IdRow> = take_vec(&mut response)?;
    Ok(rows.into_iter().next().map(|row| row.id))
}

#[tracing::instrument(skip(db))]
pub async fn mention_exists(
    db: &DB,
    case_id: &RecordId,
    evidence_id: &RecordId,
    artifact_id: Option<&RecordId>,
    span_text: Option<&str>,
    entity_id: &RecordId,
) -> anyhow::Result<bool> {
    let mut response = db
        .query(
            "SELECT count() AS count FROM mention
            WHERE case_id = $case_id
            AND evidence_id = $evidence_id
            AND entity_id = $entity_id
            AND IF $artifact_id != NONE THEN artifact_id = $artifact_id ELSE artifact_id = NONE END
            AND IF $span_text != NONE THEN span_text = $span_text ELSE span_text = NONE END
            GROUP ALL",
        )
        .bind(object! {
            case_id: case_id.clone(),
            evidence_id: evidence_id.clone(),
            artifact_id: artifact_id.cloned(),
            span_text: span_text.map(str::to_string),
            entity_id: entity_id.clone(),
        })
        .await
        .context("failed to check mention existence")?;

    #[derive(SurrealValue, Debug)]
    struct CountRow {
        count: i64,
    }

    let rows: Vec<CountRow> = take_vec(&mut response)?;
    Ok(rows.first().is_some_and(|row| row.count > 0))
}

#[tracing::instrument(skip(db))]
pub async fn relation_exists(
    db: &DB,
    case_id: &RecordId,
    from_id: &RecordId,
    to_id: &RecordId,
    kind: RelationKind,
) -> anyhow::Result<bool> {
    let mut response = db
        .query(
            "SELECT count() AS count FROM relation
            WHERE case_id = $case_id AND from_id = $from_id AND to_id = $to_id AND kind = $kind
            GROUP ALL",
        )
        .bind(object! {
            case_id: case_id.clone(),
            from_id: from_id.clone(),
            to_id: to_id.clone(),
            kind: kind,
        })
        .await
        .context("failed to check relation existence")?;

    #[derive(SurrealValue, Debug)]
    struct CountRow {
        count: i64,
    }

    let rows: Vec<CountRow> = take_vec(&mut response)?;
    Ok(rows.first().is_some_and(|row| row.count > 0))
}

#[tracing::instrument(skip(db))]
pub async fn neighbors(
    db: &DB,
    entity_id: &RecordId,
    hops: u32,
) -> anyhow::Result<Vec<RecordId>> {
    if hops == 0 {
        return Ok(vec![entity_id.clone()]);
    }

    let mut visited = std::collections::HashSet::new();
    let mut frontier = vec![entity_id.clone()];
    visited.insert(record_key(entity_id));

    for _ in 0..hops {
        let mut next = Vec::new();
        for current in &frontier {
            let relations = list_relations_for_entity(db, current).await?;
            for relation in relations {
                for neighbor in [&relation.from_id, &relation.to_id] {
                    if neighbor == current {
                        continue;
                    }
                    let key = record_key(neighbor);
                    if visited.insert(key) {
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

    visited.remove(&record_key(entity_id));
    Ok(frontier)
}

pub async fn list_entity_ids_by_case(
    db: &DB,
    case_id: &RecordId,
    table: Option<&str>,
) -> anyhow::Result<Vec<RecordId>> {
    let tables = if let Some(table) = table {
        vec![table.to_string()]
    } else {
        vec![
            "person", "company", "organization", "document", "event", "role", "location", "value",
        ]
        .into_iter()
        .map(str::to_string)
        .collect()
    };

    let mut ids = Vec::new();
    for table in tables {
        let query = format!("SELECT id FROM {table} WHERE case_id = $case_id");
        let mut response = db
            .query(query)
            .bind(object! { case_id: case_id.clone() })
            .await
            .with_context(|| format!("failed to list entities from {table}"))?;

        #[derive(SurrealValue, Debug)]
        struct IdRow {
            id: RecordId,
        }

        let rows: Vec<IdRow> = take_vec(&mut response)?;
        ids.extend(rows.into_iter().map(|row| row.id));
    }
    Ok(ids)
}

fn name_field_for_table(table: &str) -> Option<&'static str> {
    match table {
        "document" | "event" | "role" => Some("title"),
        "person" | "company" | "organization" | "location" => Some("name"),
        "value" => None,
        _ => Some("name"),
    }
}

fn normalize_name(name: &str) -> String {
    name.trim().to_ascii_lowercase()
}

fn record_key(id: &RecordId) -> String {
    id.to_sql()
}
