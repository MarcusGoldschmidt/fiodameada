use anyhow::Context;
use meada_core::{RuntimeError, SourceConfig};
use surrealdb::types::{RecordId, RecordIdKey, ToSql};

pub fn record_id_to_string(id: &RecordId) -> String {
    let key = match &id.key {
        RecordIdKey::String(s) => s.clone(),
        RecordIdKey::Uuid(u) => u.to_string(),
        RecordIdKey::Number(n) => n.to_string(),
        _ => return id.to_sql(),
    };
    format!("{}:{}", id.table, key)
}

pub fn parse_record_id(value: &str) -> anyhow::Result<RecordId> {
    RecordId::parse_simple(value).with_context(|| format!("invalid record id: {value}"))
}

pub fn parse_job_id(packet_id: &str) -> anyhow::Result<RecordId> {
    parse_record_id(packet_id)
}

pub fn source_kind(config: &SourceConfig) -> &'static str {
    match config {
        SourceConfig::Folder { .. } => "folder",
        SourceConfig::Runtime { .. } => "runtime",
    }
}

pub fn job_status(result: &Result<(), RuntimeError>) -> &'static str {
    match result {
        Ok(()) => "ok",
        Err(RuntimeError::Skipped(_)) => "skipped",
        Err(RuntimeError::Retryable(_)) => "retryable",
        Err(RuntimeError::Fatal(_)) => "fatal",
        Err(RuntimeError::Other { .. }) => "error",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use surrealdb::types::ToSql;

    #[test]
    fn record_id_payload_format() {
        let id = RecordId::new("case", "abc-123");
        let payload = record_id_to_string(&id);
        let parsed = parse_record_id(&payload).unwrap();
        assert_eq!(parsed, id);
    }

    #[test]
    fn record_id_to_sql_differs_from_payload() {
        let id = RecordId::new("case", "abc-123");
        assert_ne!(id.to_sql(), record_id_to_string(&id));
    }
}
