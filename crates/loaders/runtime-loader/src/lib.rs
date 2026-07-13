mod params;

use std::path::Path;

use meada_core::SessionEventsConfig;
use meada_loader::{FsLoaderSession, LoaderError, Pagination, RetryableReason, SessionFinish};
use meada_runtime::{LoaderParams, LoaderSessionBridge, RuntimeBuilder};

pub use params::load_runtime_params;

pub async fn execute_runtime_loader(
    pagination: Pagination,
    inline_threshold: u64,
    events_config: SessionEventsConfig,
    script: &Path,
    params: &serde_json::Value,
) -> Result<SessionFinish, LoaderError> {
    let script = script.to_path_buf();
    let params = params.clone();

    tokio::task::spawn_blocking(move || {
        run_runtime_loader(pagination, inline_threshold, events_config, &script, &params)
    })
    .await
    .map_err(|err| LoaderError::Other {
        message: format!("runtime loader task failed: {err}"),
    })?
}

fn run_runtime_loader(
    pagination: Pagination,
    inline_threshold: u64,
    events_config: SessionEventsConfig,
    script: &Path,
    params: &serde_json::Value,
) -> Result<SessionFinish, LoaderError> {
    // TODO(golds): use a single runtime for all loaders.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|err| LoaderError::Other {
            message: err.to_string(),
        })?;

    runtime.block_on(async {
        let session = FsLoaderSession::new(pagination, inline_threshold, events_config).map_err(
            |err| LoaderError::Other {
                message: err.to_string(),
            },
        )?;

        let bridge = LoaderSessionBridge::attach_fs(session);
        let bridge_for_state = bridge.clone();
        let params = params.clone();

        let mut meada_runtime = RuntimeBuilder::new()
            .op_state(move |state| {
                state.put(LoaderParams::new(params));
                let _ = state.take::<LoaderSessionBridge>();
                state.put(bridge_for_state);
            })
            .build()
            .map_err(map_runtime_error)?;

        meada_runtime
            .execute_loader_module(script)
            .await
            .map_err(map_runtime_error)?;

        let session = bridge.take_fs_session().await.map_err(map_runtime_error)?;

        Ok(session.finish())
    })
}

fn map_runtime_error(error: meada_runtime::RuntimeError) -> LoaderError {
    let message = error.to_string();
    if message.contains("timeout") || message.contains("TimedOut") {
        return LoaderError::Retryable(RetryableReason::Timeout {
            operation: "runtime loader".to_string(),
        });
    }
    if message.contains("network") || message.contains("connection") {
        return LoaderError::Retryable(RetryableReason::Network { message });
    }
    LoaderError::Other { message }
}
