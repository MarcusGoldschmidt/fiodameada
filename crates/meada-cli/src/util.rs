use std::io::IsTerminal;

use surrealdb::types::{RecordId, RecordIdKey, ToSql};

pub fn format_record_id(id: &RecordId) -> String {
    let key = match &id.key {
        RecordIdKey::String(s) => s.clone(),
        RecordIdKey::Uuid(u) => u.to_string(),
        RecordIdKey::Number(n) => n.to_string(),
        _ => return id.to_sql(),
    };
    format!("{}:{}", id.table, key)
}

pub fn should_use_tui(no_tui: bool) -> bool {
    !no_tui && std::io::stdout().is_terminal()
}

pub fn should_emit_json(explicit_json: bool) -> bool {
    explicit_json || !std::io::stdout().is_terminal()
}

pub fn should_keep_server_alive(no_tui: bool, http_enabled: bool) -> bool {
    http_enabled && (should_use_tui(no_tui) || std::io::stdout().is_terminal())
}
