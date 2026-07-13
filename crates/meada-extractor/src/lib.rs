pub mod artifact;
pub mod content;
pub mod derived_evidence;
pub mod error;
pub mod evidence;
pub mod extractor;
pub mod pagination;
pub mod result;
pub mod session;

#[cfg(feature = "testing")]
pub mod testing;

pub use artifact::{
    Artifact, ArtifactContent, ArtifactGroup, ArtifactSpec, ArtifactValue, MetadataTagEntry,
    MetadataValue, RegexMatchEntry, RegexMatchesValue,
};
pub use derived_evidence::{
    DerivedEvidence, DerivedEvidenceContent, DerivedEvidenceSpec, derived_evidence_properties,
};
pub use error::{ExtractorError, FatalReason, RetryableReason, SkipReason};
pub use content::{ContentSource, local_path, open_reader, read_bytes, resolve_content_source};
pub use evidence::EvidenceInput;
pub use extractor::Extractor;
pub use pagination::{Pagination, PaginationKind};
pub use result::ExtractResult;
pub use session::ExtractorSession;
