use meada_core::{
    AskToolingView, ChatAskResult, ChatMessageRole, CommunityView, Company, Document,
    EntityDetailView, EntityRecord, EntityView, Event, GraphContextHit, ListRelationsFilter,
    LlmCallContext, LlmCallKind, Location, MentionView, Organization, Person, RagConfig,
    RelationView, RetrieveMode, RetrieveRequest, Role, SubgraphView, Value,
};
use meada_db::{cases, entities, graph_communities, llm_calls::LlmCallLinks, DB};
use meada_graph::{build_subgraph, enrich_citations_from_graph, graph_context_blocks, graph_retrieve};
use meada_ai::{
    build_ask_response_with_blocks, build_ask_response_with_history, resolve_embedding_provider,
    resolve_generation_provider, to_answer_view,
};
use meada_worker::{parse_record_id, record_id_to_string};
use surrealdb::types::RecordId;

use crate::llm_calls::{history_to_llm_context, persist_api_llm_call};
use crate::retrieve::to_chunk_hit_views;

pub async fn retrieve_with_graph(
    db: &DB,
    case_id: &RecordId,
    request: RetrieveRequest,
) -> anyhow::Result<meada_core::RetrieveResponse> {
    let case = cases::get_case(db, case_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("case not found"))?;

    let rag_config = RagConfig::from_metadata(&case.metadata);
    if !rag_config.enabled {
        anyhow::bail!("rag is disabled for this case");
    }

    let embedder = resolve_embedding_provider(&rag_config.embedding);
    let query_embedding = embedder.embed_one(&request.query).await.ok();

    graph_retrieve(
        db,
        case_id,
        &request,
        &rag_config,
        query_embedding.as_deref(),
    )
    .await
}

pub async fn ask_case_with_graph(
    db: &DB,
    case_id: &RecordId,
    query: String,
    top_k: u32,
    mode: RetrieveMode,
) -> anyhow::Result<meada_core::RagAnswerView> {
    let case = cases::get_case(db, case_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("case not found"))?;

    let rag_config = RagConfig::from_metadata(&case.metadata);
    if !rag_config.enabled {
        anyhow::bail!("rag is disabled for this case");
    }

    let effective_mode = if rag_config.graph.enabled
        && matches!(mode, RetrieveMode::Hybrid | RetrieveMode::Keyword | RetrieveMode::Semantic)
    {
        RetrieveMode::HybridGraph
    } else {
        mode
    };

    let retrieve_request = RetrieveRequest {
        query: query.clone(),
        mode: effective_mode,
        top_k,
        filters: Default::default(),
    };

    let retrieved = retrieve_with_graph(db, case_id, retrieve_request).await?;
    let graph_blocks = graph_context_blocks(&retrieved.graph_context);

    let generator = resolve_generation_provider(&rag_config.generation);
    let llm_result = build_ask_response_with_blocks(
        &query,
        &retrieved,
        &graph_blocks,
        generator.as_ref(),
    )
    .await?;

    let context = LlmCallContext {
        query: Some(query),
        hits: to_chunk_hit_views(retrieved.clone()),
        graph_context: retrieved.graph_context.clone(),
        ..Default::default()
    };
    if let Some(call) = llm_result.call {
        let error = llm_result.value.as_ref().err().map(|e| e.to_string());
        let _ = persist_api_llm_call(
            db,
            case_id,
            LlmCallKind::Ask,
            call,
            context,
            LlmCallLinks::default(),
            error,
        )
        .await?;
    }

    Ok(llm_result.value?)
}

pub async fn ask_case_for_chat(
    db: &DB,
    case_id: &RecordId,
    query: String,
    top_k: u32,
    mode: RetrieveMode,
    history: &[(ChatMessageRole, String)],
) -> anyhow::Result<ChatAskResult> {
    let case = cases::get_case(db, case_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("case not found"))?;

    let rag_config = RagConfig::from_metadata(&case.metadata);
    if !rag_config.enabled {
        anyhow::bail!("rag is disabled for this case");
    }
    if !rag_config.graph.enabled {
        anyhow::bail!("chat requires GraphRAG to be enabled for this case");
    }

    let effective_mode = match mode {
        RetrieveMode::HybridGraph | RetrieveMode::GlobalGraph => mode,
        RetrieveMode::Hybrid | RetrieveMode::Keyword | RetrieveMode::Semantic => {
            anyhow::bail!("chat requires hybrid_graph or global_graph mode");
        }
    };

    let retrieve_request = RetrieveRequest {
        query: query.clone(),
        mode: effective_mode,
        top_k,
        filters: Default::default(),
    };

    let retrieved = retrieve_with_graph(db, case_id, retrieve_request).await?;
    let graph_blocks = graph_context_blocks(&retrieved.graph_context);
    let graph_context = retrieved.graph_context.clone();
    let hits = crate::retrieve::to_chunk_hit_views(retrieved.clone());

    let generator = resolve_generation_provider(&rag_config.generation);
    let model = generator.model_name().to_string();

    let llm_result = build_ask_response_with_history(
        &query,
        history,
        &retrieved,
        &graph_blocks,
        generator.as_ref(),
    )
    .await?;
    let mut answer = llm_result.value?;
    enrich_citations_from_graph(&mut answer.citations, &graph_context);

    let justification = answer.justification.clone();
    let answer_view = to_answer_view(answer);

    Ok(ChatAskResult {
        answer: answer_view,
        tooling: AskToolingView {
            requested_mode: mode,
            effective_mode,
            top_k,
            model,
            justification,
            hits: hits.clone(),
            graph_context: graph_context.clone(),
        },
        llm_call: llm_result.call,
        llm_context: Some(LlmCallContext {
            query: Some(query),
            hits,
            graph_context,
            history: history_to_llm_context(history),
            ..Default::default()
        }),
    })
}

pub async fn list_entities(
    db: &DB,
    case_id: &RecordId,
    entity_type: Option<&str>,
) -> anyhow::Result<Vec<EntityView>> {
    let ids = entities::list_entity_ids_by_case(db, case_id, entity_type).await?;
    let mut views = Vec::new();
    for id in ids {
        if let Some(view) = entity_view_from_id(db, &id).await? {
            views.push(view);
        }
    }
    Ok(views)
}

pub async fn get_entity_detail(
    db: &DB,
    entity_id: &RecordId,
) -> anyhow::Result<Option<EntityDetailView>> {
    let Some(view) = entity_view_from_id(db, entity_id).await? else {
        return Ok(None);
    };

    let mentions = entities::list_mentions_by_entity(db, entity_id).await?;
    let data = entity_json(db, entity_id).await?;

    Ok(Some(EntityDetailView {
        id: view.id,
        entity_type: view.entity_type,
        display_name: view.display_name,
        table: view.table,
        data,
        mentions: mentions
            .into_iter()
            .map(|mention| MentionView {
                id: record_id_to_string(&mention.id),
                entity_id: record_id_to_string(&mention.entity_id),
                evidence_id: mention.evidence_id.as_ref().map(record_id_to_string),
                root_evidence_id: mention.root_evidence_id.as_ref().map(record_id_to_string),
                artifact_id: mention.artifact_id.as_ref().map(record_id_to_string),
                span_text: mention.span_text,
                confidence: mention.confidence,
                extractor: mention.extractor,
            })
            .collect(),
    }))
}

pub async fn list_relations(
    db: &DB,
    case_id: &RecordId,
    filter: ListRelationsFilter,
) -> anyhow::Result<Vec<RelationView>> {
    let relations = entities::list_relations_by_case(db, case_id, &filter).await?;
    Ok(relations
        .into_iter()
        .map(|relation| RelationView {
            id: record_id_to_string(&relation.id),
            kind: relation.kind,
            from_id: record_id_to_string(&relation.from_id),
            to_id: record_id_to_string(&relation.to_id),
            evidence_ids: relation
                .evidence_ids
                .iter()
                .map(record_id_to_string)
                .collect(),
            mention_ids: relation
                .mention_ids
                .iter()
                .map(record_id_to_string)
                .collect(),
            confidence: relation.confidence,
            review_status: relation.review_status,
            justification: relation.justification,
        })
        .collect())
}

pub async fn get_subgraph(
    db: &DB,
    entity_id: &RecordId,
    depth: u32,
) -> anyhow::Result<SubgraphView> {
    build_subgraph(db, entity_id, depth).await
}

pub async fn list_communities(
    db: &DB,
    case_id: &RecordId,
) -> anyhow::Result<Vec<CommunityView>> {
    let communities = graph_communities::list_graph_communities_by_case(db, case_id).await?;
    Ok(communities
        .into_iter()
        .map(|community| CommunityView {
            id: record_id_to_string(&community.id),
            label: community.label,
            summary: community.summary,
            member_count: community.member_count,
            entity_ids: community
                .entity_ids
                .iter()
                .map(record_id_to_string)
                .collect(),
            relation_ids: community
                .relation_ids
                .iter()
                .map(record_id_to_string)
                .collect(),
        })
        .collect())
}

pub async fn entity_view_from_id(db: &DB, entity_id: &RecordId) -> anyhow::Result<Option<EntityView>> {
    let table = entity_id.table.as_str();
    match table {
        "person" => {
            if let Some(entity) = entities::get_entity::<Person>(db, entity_id).await? {
                return Ok(Some(EntityView {
                    id: record_id_to_string(entity_id),
                    entity_type: "person".to_string(),
                    display_name: entity.display_name().to_string(),
                    table: table.to_string(),
                }));
            }
        }
        "company" => {
            if let Some(entity) = entities::get_entity::<Company>(db, entity_id).await? {
                return Ok(Some(EntityView {
                    id: record_id_to_string(entity_id),
                    entity_type: "company".to_string(),
                    display_name: entity.display_name().to_string(),
                    table: table.to_string(),
                }));
            }
        }
        "organization" => {
            if let Some(entity) = entities::get_entity::<Organization>(db, entity_id).await? {
                return Ok(Some(EntityView {
                    id: record_id_to_string(entity_id),
                    entity_type: "organization".to_string(),
                    display_name: entity.display_name().to_string(),
                    table: table.to_string(),
                }));
            }
        }
        "document" => {
            if let Some(entity) = entities::get_entity::<Document>(db, entity_id).await? {
                return Ok(Some(EntityView {
                    id: record_id_to_string(entity_id),
                    entity_type: "document".to_string(),
                    display_name: entity.display_name().to_string(),
                    table: table.to_string(),
                }));
            }
        }
        "event" => {
            if let Some(entity) = entities::get_entity::<Event>(db, entity_id).await? {
                return Ok(Some(EntityView {
                    id: record_id_to_string(entity_id),
                    entity_type: "event".to_string(),
                    display_name: entity.display_name().to_string(),
                    table: table.to_string(),
                }));
            }
        }
        "role" => {
            if let Some(entity) = entities::get_entity::<Role>(db, entity_id).await? {
                return Ok(Some(EntityView {
                    id: record_id_to_string(entity_id),
                    entity_type: "role".to_string(),
                    display_name: entity.display_name().to_string(),
                    table: table.to_string(),
                }));
            }
        }
        "location" => {
            if let Some(entity) = entities::get_entity::<Location>(db, entity_id).await? {
                return Ok(Some(EntityView {
                    id: record_id_to_string(entity_id),
                    entity_type: "location".to_string(),
                    display_name: entity.display_name().to_string(),
                    table: table.to_string(),
                }));
            }
        }
        "value" => {
            if let Some(entity) = entities::get_entity::<Value>(db, entity_id).await? {
                return Ok(Some(EntityView {
                    id: record_id_to_string(entity_id),
                    entity_type: "value".to_string(),
                    display_name: entity.display_name().to_string(),
                    table: table.to_string(),
                }));
            }
        }
        _ => {}
    }
    Ok(None)
}

async fn entity_json(db: &DB, entity_id: &RecordId) -> anyhow::Result<serde_json::Value> {
    let table = entity_id.table.as_str();
    match table {
        "person" => {
            if let Some(entity) = entities::get_entity::<Person>(db, entity_id).await? {
                return Ok(serde_json::json!({
                    "name": entity.name,
                    "aliases": entity.aliases,
                    "identifiers": entity.identifiers,
                }));
            }
        }
        "company" => {
            if let Some(entity) = entities::get_entity::<Company>(db, entity_id).await? {
                return Ok(serde_json::json!({
                    "name": entity.name,
                    "aliases": entity.aliases,
                    "cnpj": entity.cnpj,
                }));
            }
        }
        "organization" => {
            if let Some(entity) = entities::get_entity::<Organization>(db, entity_id).await? {
                return Ok(serde_json::json!({
                    "name": entity.name,
                    "kind": entity.kind,
                }));
            }
        }
        "document" => {
            if let Some(entity) = entities::get_entity::<Document>(db, entity_id).await? {
                return Ok(serde_json::json!({
                    "title": entity.title,
                    "doc_type": entity.doc_type,
                    "date": entity.date,
                    "signed_at": entity.signed_at,
                }));
            }
        }
        "event" => {
            if let Some(entity) = entities::get_entity::<Event>(db, entity_id).await? {
                return Ok(serde_json::json!({
                    "title": entity.title,
                    "occurred_at": entity.occurred_at,
                }));
            }
        }
        "role" => {
            if let Some(entity) = entities::get_entity::<Role>(db, entity_id).await? {
                return Ok(serde_json::json!({
                    "title": entity.title,
                }));
            }
        }
        "location" => {
            if let Some(entity) = entities::get_entity::<Location>(db, entity_id).await? {
                return Ok(serde_json::json!({
                    "name": entity.name,
                    "geo": entity.geo,
                }));
            }
        }
        "value" => {
            if let Some(entity) = entities::get_entity::<Value>(db, entity_id).await? {
                return Ok(serde_json::json!({
                    "amount": entity.amount,
                    "currency": entity.currency,
                    "date": entity.date,
                }));
            }
        }
        _ => {}
    }
    Ok(serde_json::json!({}))
}

pub fn parse_entity_id(value: &str) -> anyhow::Result<RecordId> {
    parse_record_id(value).map_err(|err| anyhow::anyhow!(err))
}

pub fn graph_context_hit_views(context: &[GraphContextHit]) -> Vec<meada_core::GraphContextHit> {
    context.to_vec()
}
