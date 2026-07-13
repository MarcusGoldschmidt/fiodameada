mod api;
#[cfg(feature = "embed-ui")]
mod static_files;

use axum::Router;

use crate::state::AppState;

pub fn router(state: AppState, api_only: bool) -> Router {
    let api_router = api::router().with_state(state);

    if api_only {
        return api_router;
    }

    #[cfg(feature = "embed-ui")]
    {
        return api_router.merge(static_files::router());
    }

    #[cfg(not(feature = "embed-ui"))]
    {
        api_router
    }
}
