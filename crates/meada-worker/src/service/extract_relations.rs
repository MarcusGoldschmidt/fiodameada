use meada_bus::Message;
use meada_core::{
    CreateRelationInput, EntityRecord, EntityType, ExtractRelationsPayload, ExtractionHints,
    FatalReason, Person, Company, Organization, ReviewStatus, ResolvedEntity, RuntimeError,
    SkipReason,
};
use meada_db::{artifacts, entities};
use meada_telemetry::record_job_processed;
use meada_ai::resolve_extraction_provider;
use std::collections::HashMap;
use std::time::Instant;
use surrealdb::types::RecordId;
use tracing::Instrument;

use crate::context::WorkerContext;
use crate::service::rag_config::get_rag_config;
use crate::service::update_graph::enqueue_update_graph;
use crate::util::{job_status, parse_record_id, record_id_to_string};

pub async fn handle_extract_relations(
    ctx: &WorkerContext,
    job_id: Option<RecordId>,
    payload: ExtractRelationsPayload,
) -> Result<(), RuntimeError> {
    let started = Instant::now();
    let span = tracing::info_span!(
        "handle_extract_relations",
        job.kind = "extract_relations",
        job.id = ?job_id,
        case_id = %payload.case_id,
        artifact_id = %payload.artifact_id,
    );
    let result = handle_extract_relations_inner(ctx, payload)
        .instrument(span)
        .await;
    record_job_processed(
        "extract_relations",
        job_status(&result),
        started.elapsed().as_millis() as u64,
    );
    result
}

#[tracing::instrument(skip(ctx, payload))]
async fn handle_extract_relations_inner(
    ctx: &WorkerContext,
    payload: ExtractRelationsPayload,
) -> Result<(), RuntimeError> {
    let case_id = parse_record_id(&payload.case_id).map_err(RuntimeError::from)?;
    let artifact_id = parse_record_id(&payload.artifact_id).map_err(RuntimeError::from)?;

    let rag_config = get_rag_config(ctx, &case_id).await?;
    if !rag_config.enabled || !rag_config.graph.enabled {
        return Err(RuntimeError::Skipped(SkipReason::NotApplicable {
            reason: "graph rag is disabled".to_string(),
        }));
    }

    let artifact = artifacts::get_artifact(&ctx.db, &artifact_id)
        .await
        .map_err(RuntimeError::from)?
        .ok_or_else(|| {
            RuntimeError::Fatal(FatalReason::NotFound {
                resource: "artifact".to_string(),
            })
        })?;

    if artifact.case_id != case_id {
        return Err(RuntimeError::Fatal(FatalReason::InvalidConfig {
            field: "case_id".to_string(),
            message: "artifact does not belong to case".to_string(),
        }));
    }

    let mentions = entities::list_mentions_by_evidence(&ctx.db, &artifact.evidence_id)
        .await
        .map_err(RuntimeError::from)?;

    if mentions.len() < 2 {
        return Err(RuntimeError::Skipped(SkipReason::NotApplicable {
            reason: "not enough entities for relation extraction".to_string(),
        }));
    }

    let mut resolved = Vec::new();
    for (index, mention) in mentions.iter().enumerate() {
        if let Some((entity_type, display_name)) =
            load_entity_meta(&ctx.db, &mention.entity_id).await?
        {
            resolved.push(ResolvedEntity {
                ref_id: index.to_string(),
                entity_id: mention.entity_id.clone(),
                entity_type,
                display_name,
            });
        }
    }

    if resolved.len() < 2 {
        return Err(RuntimeError::Skipped(SkipReason::NotApplicable {
            reason: "not enough resolvable entities for relation extraction".to_string(),
        }));
    }

    let context_text = artifact.search_text.clone().unwrap_or_default();
    let extractor = resolve_extraction_provider(&rag_config.graph.extraction);
    let hints = ExtractionHints {
        case_id: record_id_to_string(&case_id),
        evidence_id: record_id_to_string(&artifact.evidence_id),
        artifact_id: Some(record_id_to_string(&artifact_id)),
    };

    let candidates = extractor
        .extract_relations(&context_text, &resolved, &hints)
        .await
        .map_err(|err| RuntimeError::Other {
            message: format!("relation extraction failed: {err}"),
        })?;

    if candidates.relations.is_empty() {
        return Err(RuntimeError::Skipped(SkipReason::NotApplicable {
            reason: "no relations suggested by extractor".to_string(),
        }));
    }

    let ref_map: HashMap<String, RecordId> = resolved
        .iter()
        .map(|entity| (entity.ref_id.clone(), entity.entity_id.clone()))
        .collect();

    let mut created_relation_ids = Vec::new();
    for candidate in candidates.relations {
        let Some(from_id) = ref_map.get(&candidate.from_ref) else {
            continue;
        };
        let Some(to_id) = ref_map.get(&candidate.to_ref) else {
            continue;
        };

        if entities::relation_exists(&ctx.db, &case_id, from_id, to_id, candidate.kind.clone())
            .await
            .map_err(RuntimeError::from)?
        {
            continue;
        }

        let mention_ids = mentions.iter().map(|mention| mention.id.clone()).collect();
        let relation = entities::create_relation(
            &ctx.db,
            CreateRelationInput {
                case_id: case_id.clone(),
                kind: candidate.kind,
                from_id: from_id.clone(),
                to_id: to_id.clone(),
                evidence_ids: vec![artifact.evidence_id.clone()],
                mention_ids,
                confidence: candidate.confidence,
                review_status: ReviewStatus::Pending,
                justification: Some(candidate.justification),
                metadata: serde_json::json!({ "artifact_id": record_id_to_string(&artifact_id) }),
            },
        )
        .await
        .map_err(RuntimeError::from)?;

        created_relation_ids.push(record_id_to_string(&relation.id));
    }

    if created_relation_ids.is_empty() {
        return Err(RuntimeError::Skipped(SkipReason::NotApplicable {
            reason: "all suggested relations already exist".to_string(),
        }));
    }

    enqueue_update_graph(ctx, &case_id, created_relation_ids).await?;
    Ok(())
}

async fn load_entity_meta(
    db: &meada_db::DB,
    entity_id: &RecordId,
) -> anyhow::Result<Option<(EntityType, String)>> {
    let table = entity_id.table.as_str();
    match table {
        "person" => {
            if let Some(entity) = entities::get_entity::<Person>(db, entity_id).await? {
                return Ok(Some((EntityType::Person, entity.display_name().to_string())));
            }
        }
        "company" => {
            if let Some(entity) = entities::get_entity::<Company>(db, entity_id).await? {
                return Ok(Some((EntityType::Company, entity.display_name().to_string())));
            }
        }
        "organization" => {
            if let Some(entity) = entities::get_entity::<Organization>(db, entity_id).await? {
                return Ok(Some((
                    EntityType::Organization,
                    entity.display_name().to_string(),
                )));
            }
        }
        _ => {}
    }
    Ok(None)
}

#[tracing::instrument(skip(ctx), fields(case_id = %record_id_to_string(case_id), artifact_id = %record_id_to_string(artifact_id)))]
pub(crate) async fn enqueue_extract_relations(
    ctx: &WorkerContext,
    case_id: &RecordId,
    artifact_id: &RecordId,
) -> Result<(), RuntimeError> {
    use meada_core::{EnqueueJobInput, ExtractRelationsPayload};
    use meada_db::jobs;
    use serde_json::json;

    let payload = ExtractRelationsPayload {
        case_id: record_id_to_string(case_id),
        artifact_id: record_id_to_string(artifact_id),
    };

    jobs::enqueue_job(
        &ctx.db,
        EnqueueJobInput {
            case_id: case_id.clone(),
            kind: crate::messages::ExtractRelationsMessage::topic().to_string(),
            topic: crate::messages::ExtractRelationsMessage::topic().to_string(),
            payload: json!(payload),
            max_attempts: ctx.config.default_max_attempts,
        },
    )
    .await
    .map_err(RuntimeError::from)?;

    Ok(())
}
