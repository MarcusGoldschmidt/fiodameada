use meada_core::ExtractorsConfig;
use meada_extractor::EvidenceInput;

pub struct PrimaryContext<'a> {
    pub bytes: &'a [u8],
    pub evidence: &'a EvidenceInput,
    pub mime: &'a str,
    pub config: &'a ExtractorsConfig,
}
