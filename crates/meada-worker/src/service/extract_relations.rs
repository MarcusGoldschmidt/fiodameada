use meada_bus::Message;
use meada_core::{
    CreateMentionInput, CreateRelationInput, Document, EntityRecord, EntityType,
    ExtractRelationsPayload, ExtractionHints, FatalReason, Location, LlmCallContext, LlmCallKind,
    LlmTraceScope, Organization, Person, Company, ReviewStatus, ResolvedEntity, RuntimeError,
    SkipReason,
};
use meada_db::{artifacts, entities, evidences, llm_calls::LlmCallLinks};
use meada_graph::resolve_entity;
use meada_telemetry::record_job_processed;
use meada_ai::{
    extract_static_relations, format_static_relation_summary, resolve_extraction_provider,
    resolve_relation_investigator, StaticArtifactView, StaticEndpoint, StaticEvidenceView,
    StaticMentionView, StaticRelationInput, StaticRelationOutput,
};
use std::collections::HashMap;
use std::time::Instant;
use surrealdb::types::RecordId;
use tracing::Instrument;

use crate::context::WorkerContext;
use crate::service::llm_calls::{entity_refs_from_resolved, record_llm_result};
use crate::service::rag_config::get_rag_config;
use crate::service::relation_investigator::{
    build_seed_context, investigate_relations, should_use_investigator, RelationInvestigationInput,
};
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
    let result = handle_extract_relations_inner(ctx, job_id.clone(), payload)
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
    job_id: Option<RecordId>,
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

    let evidence = evidences::get_evidence(&ctx.db, &artifact.evidence_id)
        .await
        .map_err(RuntimeError::from)?
        .ok_or_else(|| {
            RuntimeError::Fatal(FatalReason::NotFound {
                resource: "evidence".to_string(),
            })
        })?;

    let parent_evidence = if let Some(parent_id) = evidence.parent_evidence_id.as_ref() {
        evidences::get_evidence(&ctx.db, parent_id)
            .await
            .map_err(RuntimeError::from)?
    } else {
        None
    };

    let sibling_artifacts =
        artifacts::list_artifacts_by_evidence(&ctx.db, &artifact.evidence_id)
            .await
            .map_err(RuntimeError::from)?;

    let mentions = entities::list_mentions_by_evidence(&ctx.db, &artifact.evidence_id)
        .await
        .map_err(RuntimeError::from)?;

    if mentions.len() < 2 {
        return Err(RuntimeError::Skipped(SkipReason::NotApplicable {
            reason: "not enough entities for relation extraction".to_string(),
        }));
    }

    let mut created_relation_ids = Vec::new();
    let mut static_summary = String::new();

    if rag_config.graph.extraction.static_enabled {
        let static_output = build_static_output(
            &ctx.db,
            &evidence,
            parent_evidence.as_ref(),
            &artifact,
            &sibling_artifacts,
            &mentions,
        )
        .await?;
        static_summary = format_static_relation_summary(&static_output);
        created_relation_ids.extend(
            persist_static_output(
                ctx,
                &case_id,
                &artifact_id,
                &artifact.evidence_id,
                parent_evidence.as_ref().map(|evidence| &evidence.id),
                &mentions,
                static_output,
            )
            .await?,
        );
    }

    let provider = rag_config.graph.extraction.provider.as_str();
    if provider == "ollama" || provider == "mock" {
        let resolved = build_resolved_entities(&ctx.db, &mentions).await?;
        if resolved.len() >= 2 {
            let hints = ExtractionHints {
                case_id: record_id_to_string(&case_id),
                evidence_id: record_id_to_string(&artifact.evidence_id),
                artifact_id: Some(record_id_to_string(&artifact_id)),
                static_entities_summary: None,
                static_relations_summary: if static_summary.is_empty() {
                    None
                } else {
                    Some(static_summary.clone())
                },
            };

            let investigator_config = rag_config.graph.extraction.investigator.clone();
            let investigation_input = RelationInvestigationInput {
                ctx,
                job_id: job_id.clone(),
                case_id: &case_id,
                evidence_id: &artifact.evidence_id,
                root_evidence_id: artifact.root_evidence_id.as_ref(),
                artifact_id: &artifact_id,
                artifact_search_text: artifact.search_text.as_deref(),
                resolved: &resolved,
                hints: &hints,
                rag_config: &rag_config,
                investigator_config: &investigator_config,
                static_summary: if static_summary.is_empty() {
                    None
                } else {
                    Some(static_summary.as_str())
                },
            };

            let (candidates, investigation_view, llm_trace_id, llm_root_call_id) =
                if should_use_investigator(&rag_config) {
                let investigator = resolve_relation_investigator(&rag_config.graph.extraction)
                    .ok_or_else(|| RuntimeError::Other {
                        message: "investigator enabled but provider unavailable".to_string(),
                    })?;
                let result =
                    investigate_relations(investigation_input, investigator.as_ref()).await?;
                (
                    result.candidates,
                    result.view,
                    result.trace_id,
                    result.root_call_id,
                )
            } else {
                let context_text = build_seed_context(&investigation_input).await?;
                let extractor = resolve_extraction_provider(&rag_config.graph.extraction);
                let mut trace = LlmTraceScope::new();
                let (candidates, _) = record_llm_result(
                    ctx,
                    &mut trace,
                    extractor
                        .extract_relations(&context_text, &resolved, &hints)
                        .await?,
                    LlmCallKind::ExtractRelations,
                    &case_id,
                    LlmCallContext {
                        seed_context: Some(context_text),
                        static_relations_summary: hints.static_relations_summary.clone(),
                        entity_refs: entity_refs_from_resolved(&resolved),
                        ..Default::default()
                    },
                    LlmCallLinks {
                        job_id: job_id.clone(),
                        artifact_id: Some(artifact_id.clone()),
                        evidence_id: Some(artifact.evidence_id.clone()),
                        ..Default::default()
                    },
                    "relation extraction failed",
                )
                .await?;

                (
                    candidates,
                    None,
                    Some(trace.trace_id),
                    trace.root_call_id.as_ref().map(record_id_to_string),
                )
            };

            created_relation_ids.extend(
                persist_llm_candidates(
                    ctx,
                    &case_id,
                    &artifact_id,
                    &artifact.evidence_id,
                    &mentions,
                    &resolved,
                    candidates.relations,
                    investigation_view,
                    llm_trace_id,
                    llm_root_call_id,
                )
                .await?,
            );
        }
    }

    if created_relation_ids.is_empty() {
        return Err(RuntimeError::Skipped(SkipReason::NotApplicable {
            reason: "no relations created by static or llm extraction".to_string(),
        }));
    }

    enqueue_update_graph(ctx, &case_id, created_relation_ids).await?;
    Ok(())
}

async fn build_static_output(
    db: &meada_db::DB,
    evidence: &meada_core::Evidence,
    parent_evidence: Option<&meada_core::Evidence>,
    artifact: &meada_core::Artifact,
    sibling_artifacts: &[meada_core::Artifact],
    mentions: &[meada_core::Mention],
) -> Result<StaticRelationOutput, RuntimeError> {
    let evidence_view = StaticEvidenceView {
        source_key: evidence.source_key.clone(),
        properties: evidence.properties.clone(),
        search_text: evidence.search_text.clone(),
    };
    let parent_view = parent_evidence.map(|parent| StaticEvidenceView {
        source_key: parent.source_key.clone(),
        properties: parent.properties.clone(),
        search_text: parent.search_text.clone(),
    });
    let artifact_view = StaticArtifactView {
        artifact_group: artifact.artifact_group.as_str().to_string(),
        value: artifact.value.0.clone(),
        search_text: artifact.search_text.clone(),
    };
    let siblings: Vec<StaticArtifactView> = sibling_artifacts
        .iter()
        .filter(|item| item.id != artifact.id)
        .map(|item| StaticArtifactView {
            artifact_group: item.artifact_group.as_str().to_string(),
            value: item.value.0.clone(),
            search_text: item.search_text.clone(),
        })
        .collect();

    let mut mention_views = Vec::with_capacity(mentions.len());
    for mention in mentions {
        let Some((entity_type, display_name)) = load_entity_meta(db, &mention.entity_id).await?
        else {
            continue;
        };
        let (Some(span_start), Some(span_end)) = (mention.span_start, mention.span_end) else {
            continue;
        };
        mention_views.push(StaticMentionView {
            entity_type,
            display_name,
            span_start,
            span_end,
        });
    }

    let mut context_text = evidence.search_text.clone().unwrap_or_default();
    if let Some(search_text) = artifact.search_text.as_deref() {
        if !context_text.is_empty() {
            context_text.push('\n');
        }
        context_text.push_str(search_text);
    }

    let input = StaticRelationInput {
        evidence: &evidence_view,
        parent_evidence: parent_view.as_ref(),
        artifact: &artifact_view,
        sibling_artifacts: &siblings,
        mentions: &mention_views,
        context_text: &context_text,
    };

    Ok(extract_static_relations(&input))
}

async fn persist_static_output(
    ctx: &WorkerContext,
    case_id: &RecordId,
    artifact_id: &RecordId,
    evidence_id: &RecordId,
    parent_evidence_id: Option<&RecordId>,
    existing_mentions: &[meada_core::Mention],
    output: StaticRelationOutput,
) -> Result<Vec<String>, RuntimeError> {
    let mut key_to_entity: HashMap<String, RecordId> = HashMap::new();
    let mut mention_entity_ids: Vec<RecordId> = existing_mentions
        .iter()
        .map(|mention| mention.entity_id.clone())
        .collect();

    for draft in output.entities {
        let entity_id = resolve_entity(&ctx.db, case_id, &draft.candidate)
            .await
            .map_err(RuntimeError::from)?;
        key_to_entity.insert(draft.key.clone(), entity_id.clone());

        if let Some(mention_draft) = draft.mention {
            if entities::mention_exists(
                &ctx.db,
                case_id,
                evidence_id,
                Some(artifact_id),
                Some(&mention_draft.span.text),
                &entity_id,
            )
            .await
            .map_err(RuntimeError::from)?
            {
                continue;
            }

            let mention = entities::create_mention(
                &ctx.db,
                CreateMentionInput {
                    case_id: case_id.clone(),
                    entity_id: entity_id.clone(),
                    evidence_id: Some(evidence_id.clone()),
                    artifact_id: Some(artifact_id.clone()),
                    span: Some(mention_draft.span),
                    confidence: Some(mention_draft.confidence),
                    extractor: mention_draft.extractor,
                },
            )
            .await
            .map_err(RuntimeError::from)?;
            mention_entity_ids.push(entity_id);
            let _ = mention;
        }
    }

    let mut created = Vec::new();
    for relation in output.relations {
        let Some(from_id) = resolve_static_endpoint(
            &relation.from,
            &key_to_entity,
            existing_mentions,
            &mention_entity_ids,
        ) else {
            continue;
        };
        let Some(to_id) = resolve_static_endpoint(
            &relation.to,
            &key_to_entity,
            existing_mentions,
            &mention_entity_ids,
        ) else {
            continue;
        };

        if entities::relation_exists(&ctx.db, case_id, &from_id, &to_id, relation.kind.clone())
            .await
            .map_err(RuntimeError::from)?
        {
            continue;
        }

        let mut evidence_ids = vec![evidence_id.clone()];
        if relation.include_parent_evidence {
            if let Some(parent_id) = parent_evidence_id {
                evidence_ids.push(parent_id.clone());
            }
        }

        let mention_ids = mention_ids_for_entities(existing_mentions, &from_id, &to_id);
        let metadata = serde_json::json!({
            "artifact_id": record_id_to_string(artifact_id),
            "extractor": "static",
            "rule": relation.rule,
        });

        let created_relation = entities::create_relation(
            &ctx.db,
            CreateRelationInput {
                case_id: case_id.clone(),
                kind: relation.kind,
                from_id,
                to_id,
                evidence_ids,
                mention_ids,
                confidence: relation.confidence,
                review_status: ReviewStatus::Pending,
                justification: Some(relation.justification),
                metadata,
            },
        )
        .await
        .map_err(RuntimeError::from)?;

        created.push(record_id_to_string(&created_relation.id));
    }

    Ok(created)
}

fn resolve_static_endpoint(
    endpoint: &StaticEndpoint,
    key_to_entity: &HashMap<String, RecordId>,
    mentions: &[meada_core::Mention],
    mention_entity_ids: &[RecordId],
) -> Option<RecordId> {
    match endpoint {
        StaticEndpoint::EntityKey(key) => key_to_entity.get(key).cloned(),
        StaticEndpoint::MentionIndex(index) => mentions
            .get(*index)
            .map(|mention| mention.entity_id.clone())
            .or_else(|| mention_entity_ids.get(*index).cloned()),
    }
}

async fn persist_llm_candidates(
    ctx: &WorkerContext,
    case_id: &RecordId,
    artifact_id: &RecordId,
    evidence_id: &RecordId,
    mentions: &[meada_core::Mention],
    resolved: &[ResolvedEntity],
    candidates: Vec<meada_core::RelationCandidate>,
    investigation_view: Option<meada_core::RelationInvestigationView>,
    llm_trace_id: Option<String>,
    llm_root_call_id: Option<String>,
) -> Result<Vec<String>, RuntimeError> {
    let ref_map: HashMap<String, RecordId> = resolved
        .iter()
        .map(|entity| (entity.ref_id.clone(), entity.entity_id.clone()))
        .collect();

    let mut created = Vec::new();
    for candidate in candidates {
        if candidate.confidence.is_none() {
            continue;
        }

        let Some(from_id) = ref_map.get(&candidate.from_ref) else {
            continue;
        };
        let Some(to_id) = ref_map.get(&candidate.to_ref) else {
            continue;
        };

        if entities::relation_exists(&ctx.db, case_id, from_id, to_id, candidate.kind.clone())
            .await
            .map_err(RuntimeError::from)?
        {
            continue;
        }

        let mention_ids = mention_ids_for_entities(mentions, from_id, to_id);
        let mut metadata = serde_json::json!({
            "artifact_id": record_id_to_string(artifact_id),
            "extractor": "llm",
        });
        if let Some(view) = &investigation_view {
            metadata["investigation"] = serde_json::to_value(view).unwrap_or_default();
        }
        if let Some(trace_id) = &llm_trace_id {
            metadata["llm_trace_id"] = serde_json::Value::String(trace_id.clone());
        }
        if let Some(root_call_id) = &llm_root_call_id {
            metadata["llm_root_call_id"] =
                serde_json::Value::String(root_call_id.clone());
        }
        if let Some(span) = &candidate.span {
            metadata["span"] = serde_json::to_value(span).unwrap_or_default();
        }

        let relation = entities::create_relation(
            &ctx.db,
            CreateRelationInput {
                case_id: case_id.clone(),
                kind: candidate.kind,
                from_id: from_id.clone(),
                to_id: to_id.clone(),
                evidence_ids: vec![evidence_id.clone()],
                mention_ids,
                confidence: candidate.confidence.unwrap(),
                review_status: ReviewStatus::Pending,
                justification: Some(candidate.justification),
                metadata,
            },
        )
        .await
        .map_err(RuntimeError::from)?;

        created.push(record_id_to_string(&relation.id));
    }

    Ok(created)
}

fn mention_ids_for_entities(
    mentions: &[meada_core::Mention],
    from_id: &RecordId,
    to_id: &RecordId,
) -> Vec<RecordId> {
    mentions
        .iter()
        .filter(|mention| mention.entity_id == *from_id || mention.entity_id == *to_id)
        .map(|mention| mention.id.clone())
        .collect()
}

async fn build_resolved_entities(
    db: &meada_db::DB,
    mentions: &[meada_core::Mention],
) -> Result<Vec<ResolvedEntity>, RuntimeError> {
    let mut resolved = Vec::new();
    for (index, mention) in mentions.iter().enumerate() {
        if let Some((entity_type, display_name)) =
            load_entity_meta(db, &mention.entity_id).await?
        {
            resolved.push(ResolvedEntity {
                ref_id: index.to_string(),
                entity_id: mention.entity_id.clone(),
                entity_type,
                display_name,
            });
        }
    }
    Ok(resolved)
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
        "document" => {
            if let Some(entity) = entities::get_entity::<Document>(db, entity_id).await? {
                return Ok(Some((EntityType::Document, entity.display_name().to_string())));
            }
        }
        "location" => {
            if let Some(entity) = entities::get_entity::<Location>(db, entity_id).await? {
                return Ok(Some((EntityType::Location, entity.display_name().to_string())));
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
