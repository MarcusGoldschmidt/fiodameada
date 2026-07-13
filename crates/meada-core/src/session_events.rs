use chrono::Utc;

use crate::config::{SessionEventLevel, SessionEventMode, SessionEventsConfig};
use crate::models::SessionEvent;

#[derive(Debug, Clone, Default)]
pub struct SessionEventCollector {
    config: SessionEventsConfig,
    events: Vec<SessionEvent>,
}

impl SessionEventCollector {
    pub fn new(config: SessionEventsConfig) -> Self {
        Self {
            config,
            events: Vec::new(),
        }
    }

    pub fn config(&self) -> SessionEventsConfig {
        self.config
    }

    pub fn events(&self) -> &[SessionEvent] {
        &self.events
    }

    pub fn take_events(self) -> Vec<SessionEvent> {
        self.events
    }

    pub fn record(
        &mut self,
        level: SessionEventLevel,
        message: impl Into<String>,
        properties: serde_json::Value,
    ) {
        if self.config.mode == SessionEventMode::Off || !level.enabled_for(self.config.min_level) {
            return;
        }

        self.events.push(SessionEvent {
            level,
            message: message.into(),
            properties,
            created_at: Utc::now(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::SessionEventLevel;

    #[test]
    fn collector_filters_by_min_level() {
        let mut collector = SessionEventCollector::new(SessionEventsConfig {
            mode: SessionEventMode::Log,
            min_level: SessionEventLevel::Warn,
        });

        collector.record(SessionEventLevel::Info, "ignored", serde_json::json!({}));
        collector.record(SessionEventLevel::Warn, "kept", serde_json::json!({"n": 1}));

        assert_eq!(collector.events().len(), 1);
        assert_eq!(collector.events()[0].message, "kept");
        assert_eq!(collector.events()[0].properties["n"], 1);
    }

    #[test]
    fn collector_off_mode_drops_events() {
        let mut collector = SessionEventCollector::new(SessionEventsConfig {
            mode: SessionEventMode::Off,
            min_level: SessionEventLevel::Trace,
        });

        collector.record(SessionEventLevel::Error, "ignored", serde_json::json!({}));
        assert!(collector.events().is_empty());
    }

    #[test]
    fn level_ordering_works() {
        assert!(SessionEventLevel::Error > SessionEventLevel::Info);
        assert!(SessionEventLevel::Info.enabled_for(SessionEventLevel::Info));
        assert!(!SessionEventLevel::Debug.enabled_for(SessionEventLevel::Info));
    }
}
