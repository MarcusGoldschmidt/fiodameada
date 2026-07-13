use meada_api::monitor::refresh_snapshot as api_refresh_snapshot;

use meada::DB;
use meada_api::{MonitorSnapshot, SourceMonitorInfo};
use surrealdb::types::RecordId;

pub async fn refresh_snapshot(
    db: &DB,
    case_id: &RecordId,
    sources: &[SourceMonitorInfo],
) -> anyhow::Result<MonitorSnapshot> {
    api_refresh_snapshot(db, case_id, sources).await
}
