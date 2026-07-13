use meada_core::RuntimeError;
use meada_loader::{FatalReason, LoaderError, RetryableReason, SkipReason};

#[test]
fn loader_error_is_runtime_error() {
    let err = LoaderError::Skipped(SkipReason::EmptyPage);
    let runtime: RuntimeError = err;
    assert!(runtime.is_skipped());
}

#[test]
fn skipped_error_is_success_path() {
    let err = LoaderError::Skipped(SkipReason::EmptyPage);
    assert!(err.is_skipped());
    assert!(!err.is_retryable());
    assert!(!err.is_fatal());
}

#[test]
fn retryable_error_is_transient() {
    let err = LoaderError::Retryable(RetryableReason::Timeout {
        operation: "read".to_string(),
    });
    assert!(err.is_retryable());
    assert!(!err.is_fatal());
}

#[test]
fn fatal_error_is_permanent() {
    let err = LoaderError::Fatal(FatalReason::NotFound {
        resource: "file".to_string(),
    });
    assert!(err.is_fatal());
    assert!(!err.is_retryable());
}

#[test]
fn anyhow_error_maps_to_other() {
    let err: RuntimeError = anyhow::anyhow!("db unavailable").into();
    assert!(err.is_retryable());
    assert!(!err.is_fatal());
    assert!(!err.is_skipped());
}
