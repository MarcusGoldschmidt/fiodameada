use surrealdb::types::{RecordId, RecordIdKey};

pub fn record_id_key(id: &RecordId) -> String {
    let key = match &id.key {
        RecordIdKey::String(value) => value.clone(),
        RecordIdKey::Uuid(value) => value.to_string(),
        RecordIdKey::Number(value) => value.to_string(),
        _ => return format!("{}:{:?}", id.table, id.key),
    };
    format!("{}:{}", id.table, key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_id_key_uses_table_colon_key_format() {
        let id = RecordId::new("case", "abc-123");
        assert_eq!(record_id_key(&id), "case:abc-123");
    }
}
