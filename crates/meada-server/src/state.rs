use std::sync::Arc;

use meada::DB;
use meada_storage::StorageService;

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<DB>,
    pub storage: Arc<dyn StorageService>,
}
