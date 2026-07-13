use meada_core::extract_indexable_body_text;
use meada_extractor::{DerivedEvidence, DerivedEvidenceContent};
use meada_loader::{Item, ItemContent};

pub fn body_text_from_item(item: &Item, mime_type: Option<&str>) -> Option<String> {
    let bytes = match &item.content {
        ItemContent::Inline { data } => data.to_vec(),
        ItemContent::StoredTemp { path } | ItemContent::Referenced { path } => {
            std::fs::read(path).ok()?
        }
    };
    extract_indexable_body_text(mime_type, &item.properties, &bytes)
}

pub fn body_text_from_derived(derived: &DerivedEvidence, mime_type: Option<&str>) -> Option<String> {
    let bytes = match &derived.content {
        DerivedEvidenceContent::Inline { data } => data.to_vec(),
        DerivedEvidenceContent::StoredTemp { path } => std::fs::read(path).ok()?,
    };
    extract_indexable_body_text(mime_type, &derived.properties, &bytes)
}
