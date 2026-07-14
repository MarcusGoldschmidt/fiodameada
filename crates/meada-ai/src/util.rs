use surrealdb::types::{RecordId, ToSql};

pub fn record_id_key(id: &RecordId) -> String {
    id.to_sql()
}
