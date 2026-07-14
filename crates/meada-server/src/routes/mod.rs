mod api;
mod mcp;
#[cfg(feature = "embed-ui")]
mod static_files;

use axum::Router;

use crate::state::AppState;

pub fn router(state: AppState, api_only: bool) -> Router {
    let mcp_service = mcp::service(state.db.clone(), state.storage.clone());
    let api_router = api::router().with_state(state);

    let router = Router::new()
        .merge(api_router)
        .nest_service("/mcp", mcp_service);

    if api_only {
        return router;
    }

    #[cfg(feature = "embed-ui")]
    {
        return router.merge(static_files::router());
    }

    #[cfg(not(feature = "embed-ui"))]
    {
        router
    }
}
