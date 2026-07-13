pub mod routes;
pub mod serve;
pub mod state;

use std::sync::Arc;

use axum::Router;
use meada::DB;
use meada_storage::StorageService;

use state::AppState;

pub fn app(db: Arc<DB>, storage: Arc<dyn StorageService>, api_only: bool) -> Router {
    let state = AppState { db, storage };
    routes::router(state, api_only)
}
