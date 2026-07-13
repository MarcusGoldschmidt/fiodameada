use std::time::Duration;

/// Erro de runtime agrupado por como o job deve reagir: pular, tentar novamente ou desistir.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum RuntimeError {
    /// Não é falha — o job vira skipped.
    #[error("skipped: {0}")]
    Skipped(#[from] SkipReason),

    /// Falha transitória — o runtime aplica retry/backoff.
    #[error("retryable: {0}")]
    Retryable(#[from] RetryableReason),

    /// Falha permanente — sem retry; o job morre ou é cancelado.
    #[error("fatal: {0}")]
    Fatal(#[from] FatalReason),

    /// Erro genérico não classificado — retry com backoff padrão.
    #[error("{message}")]
    Other { message: String },
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SkipReason {
    #[error("already processed: {key}")]
    AlreadyProcessed { key: String },

    #[error("already extracted: {artifact_key}")]
    AlreadyExtracted { artifact_key: String },

    #[error("filtered out by rule: {rule}")]
    FilteredOut { rule: String },

    #[error("unsupported mime type: {mime_type}")]
    UnsupportedMimeType { mime_type: String },

    #[error("empty page")]
    EmptyPage,

    #[error("empty content")]
    EmptyContent,

    #[error("duplicate item: {item_id}")]
    DuplicateItem { item_id: String },

    #[error("duplicate artifact: {artifact_id}")]
    DuplicateArtifact { artifact_id: String },

    #[error("not applicable: {reason}")]
    NotApplicable { reason: String },

    #[error("deprecated: {message}")]
    Deprecated { message: String },
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum RetryableReason {
    #[error("rate limited")]
    RateLimited { retry_after: Option<Duration> },

    #[error("timeout during {operation}")]
    Timeout { operation: String },

    #[error("network error: {message}")]
    Network { message: String },

    #[error("server error ({status}): {message}")]
    ServerError { status: u16, message: String },

    #[error("temp io error: {message}")]
    TempIo { message: String },

    #[error("temporary error: {message}")]
    Temporary { message: String },
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FatalReason {
    #[error("corrupt content: {message}")]
    CorruptContent { message: String },

    #[error("unsupported format: {format}")]
    UnsupportedFormat { format: String },

    #[error("unauthorized: {message}")]
    Unauthorized { message: String },

    #[error("forbidden: {message}")]
    Forbidden { message: String },

    #[error("not found: {resource}")]
    NotFound { resource: String },

    #[error("invalid pagination: {message}")]
    InvalidPagination { message: String },

    #[error("invalid config field {field}: {message}")]
    InvalidConfig { field: String, message: String },

    #[error("parse error: {message}")]
    ParseError { message: String },

    #[error("unsupported pagination kind: {kind}")]
    UnsupportedPagination { kind: String },

    #[error("size limit exceeded: {size} > {limit}")]
    SizeLimitExceeded { size: u64, limit: u64 },

    #[error("internal error: {message}")]
    Internal { message: String },
}

impl RuntimeError {
    pub fn is_skipped(&self) -> bool {
        matches!(self, RuntimeError::Skipped(_))
    }

    pub fn is_retryable(&self) -> bool {
        matches!(self, RuntimeError::Retryable(_) | RuntimeError::Other { .. })
    }

    pub fn is_fatal(&self) -> bool {
        matches!(self, RuntimeError::Fatal(_))
    }

    /// Tempo mínimo de espera antes do retry, quando informado pela fonte.
    pub fn retry_after(&self) -> Option<Duration> {
        match self {
            RuntimeError::Retryable(RetryableReason::RateLimited { retry_after }) => *retry_after,
            _ => None,
        }
    }

    /// Descrição legível para `Job.last_error` e auditoria.
    pub fn display_reason(&self) -> String {
        self.to_string()
    }
}

impl From<anyhow::Error> for RuntimeError {
    fn from(err: anyhow::Error) -> Self {
        RuntimeError::Other {
            message: format!("{err:#}"),
        }
    }
}
