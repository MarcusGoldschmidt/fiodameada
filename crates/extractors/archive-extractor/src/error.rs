#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveError {
    Skip(String),
    Corrupt(String),
    Encrypted,
    SizeLimit { size: u64, limit: u64 },
    EntryLimit { count: u64, limit: u64 },
    PathTraversal(String),
}

impl ArchiveError {
    pub fn skip(reason: impl Into<String>) -> Self {
        Self::Skip(reason.into())
    }

    pub fn corrupt(message: impl Into<String>) -> Self {
        Self::Corrupt(message.into())
    }
}

impl std::fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Skip(reason) => write!(f, "skipped: {reason}"),
            Self::Corrupt(message) => write!(f, "corrupt: {message}"),
            Self::Encrypted => write!(f, "encrypted archive"),
            Self::SizeLimit { size, limit } => {
                write!(f, "entry size {size} exceeds limit {limit}")
            }
            Self::EntryLimit { count, limit } => {
                write!(f, "entry count {count} exceeds limit {limit}")
            }
            Self::PathTraversal(path) => write!(f, "unsafe archive path: {path}"),
        }
    }
}

impl std::error::Error for ArchiveError {}
