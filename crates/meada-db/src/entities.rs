use crate::case_validate::{ensure_case_exists, ensure_record_belongs_to_case};
use crate::DB;
use crate::query::{take_one, take_option};
use anyhow::Context;
use meada_core::{
    Company, CreateCompanyInput, CreateDocumentInput, CreateEventInput, CreateLocationInput,
    CreateMentionInput, CreateOrganizationInput, CreatePersonInput, CreateRelationInput,
    CreateRoleInput, CreateValueInput, Document, Event, Location, Mention, Organization, Person,
    Relation, Role, UpdateDocumentInput, UpdateRelationInput, Value,
};
use surrealdb::types::{RecordId, SurrealValue, object};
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
    let id = RecordId::new("mention", Uuid::new_v4().to_string());
    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                entity_id = $entity_id,
                evidence_id = $evidence_id,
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
            artifact_id: input.artifact_id,
            span_start: input.span.start as i64,
            span_end: input.span.end as i64,
            span_text: input.span.text,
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
