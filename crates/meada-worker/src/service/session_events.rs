use meada_core::{
    SessionEvent, SessionEventInput, SessionEventLevel, SessionEventMode, RuntimeError,
};
use meada_db::session_events;
use surrealdb::types::RecordId;

use crate::context::WorkerContext;
use crate::util::record_id_to_string;

pub enum SessionEventParent {
    LoaderPagination(RecordId),
    ExtractorRun(RecordId),
}

pub async fn flush_session_events(
    ctx: &WorkerContext,
    case_id: &RecordId,
    parent: SessionEventParent,
    events: Vec<SessionEvent>,
) -> Result<(), RuntimeError> {
    if events.is_empty() {
        return Ok(());
    }

    match ctx.config.session_events.mode {
        SessionEventMode::Off => Ok(()),
        SessionEventMode::Log => {
            for event in events {
                emit_tracing_event(case_id, &parent, &event);
            }
            Ok(())
        }
        SessionEventMode::Store => {
            let (loader_pagination_id, extractor_run_id) = match &parent {
                SessionEventParent::LoaderPagination(id) => (Some(id.clone()), None),
                SessionEventParent::ExtractorRun(id) => (None, Some(id.clone())),
            };

            let inputs = events
                .into_iter()
                .map(|event| SessionEventInput {
                    case_id: case_id.clone(),
                    loader_pagination_id: loader_pagination_id.clone(),
                    extractor_run_id: extractor_run_id.clone(),
                    level: event.level,
                    message: event.message,
                    properties: event.properties,
                    created_at: event.created_at,
                })
                .collect();

            session_events::record_session_events(&ctx.db, inputs)
                .await
                .map_err(RuntimeError::from)?;
            Ok(())
        }
    }
}

fn emit_tracing_event(case_id: &RecordId, parent: &SessionEventParent, event: &SessionEvent) {
    let case_id = record_id_to_string(case_id);
    let parent_kind;
    let parent_id;

    match parent {
        SessionEventParent::LoaderPagination(id) => {
            parent_kind = "loader_pagination";
            parent_id = record_id_to_string(id);
        }
        SessionEventParent::ExtractorRun(id) => {
            parent_kind = "extractor_run";
            parent_id = record_id_to_string(id);
        }
    }

    let properties = event.properties.to_string();

    match event.level {
        SessionEventLevel::Trace => tracing::trace!(
            case_id = %case_id,
            parent_kind = %parent_kind,
            parent_id = %parent_id,
            session_event.level = ?event.level,
            session_event.message = %event.message,
            session_event.properties = %properties,
            "session event"
        ),
        SessionEventLevel::Debug => tracing::debug!(
            case_id = %case_id,
            parent_kind = %parent_kind,
            parent_id = %parent_id,
            session_event.level = ?event.level,
            session_event.message = %event.message,
            session_event.properties = %properties,
            "session event"
        ),
        SessionEventLevel::Info => tracing::info!(
            case_id = %case_id,
            parent_kind = %parent_kind,
            parent_id = %parent_id,
            session_event.level = ?event.level,
            session_event.message = %event.message,
            session_event.properties = %properties,
            "session event"
        ),
        SessionEventLevel::Warn => tracing::warn!(
            case_id = %case_id,
            parent_kind = %parent_kind,
            parent_id = %parent_id,
            session_event.level = ?event.level,
            session_event.message = %event.message,
            session_event.properties = %properties,
            "session event"
        ),
        SessionEventLevel::Error => tracing::error!(
            case_id = %case_id,
            parent_kind = %parent_kind,
            parent_id = %parent_id,
            session_event.level = ?event.level,
            session_event.message = %event.message,
            session_event.properties = %properties,
            "session event"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use meada_core::SessionEventsConfig;

    #[test]
    fn default_config_is_log_info() {
        let config = SessionEventsConfig::default();
        assert_eq!(config.mode, SessionEventMode::Log);
        assert_eq!(config.min_level, SessionEventLevel::Info);
    }
}
