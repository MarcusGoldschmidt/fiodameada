use std::collections::HashSet;

use serde_json::Value;

pub const PRIMARY_SKIP_HANDLERS_KEY: &str = "primary_skip_handlers";

pub mod handler {
    pub const METADATA: &str = "metadata";
    pub const ARCHIVE: &str = "archive";
    pub const PDF_TEXT: &str = "pdf_text";
    pub const PDF_IMAGES: &str = "pdf_images";
    pub const REGEX: &str = "regex";
}

pub fn primary_skip_handlers(properties: &Value) -> HashSet<String> {
    properties
        .get(PRIMARY_SKIP_HANDLERS_KEY)
        .and_then(|value| value.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

pub fn merge_primary_skip_handlers(
    properties: &mut Value,
    skip_primary_handlers: &[String],
) {
    if skip_primary_handlers.is_empty() {
        return;
    }

    if let Some(object) = properties.as_object_mut() {
        object.insert(
            PRIMARY_SKIP_HANDLERS_KEY.to_string(),
            Value::Array(
                skip_primary_handlers
                    .iter()
                    .map(|handler| Value::String(handler.clone()))
                    .collect(),
            ),
        );
    } else {
        *properties = serde_json::json!({
            PRIMARY_SKIP_HANDLERS_KEY: skip_primary_handlers,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn primary_skip_handlers_reads_array_from_properties() {
        let properties = json!({
            "primary_skip_handlers": ["metadata", "regex"]
        });
        let skip = primary_skip_handlers(&properties);
        assert!(skip.contains("metadata"));
        assert!(skip.contains("regex"));
    }

    #[test]
    fn primary_skip_handlers_returns_empty_when_missing() {
        assert!(primary_skip_handlers(&json!({})).is_empty());
    }

    #[test]
    fn merge_primary_skip_handlers_updates_object() {
        let mut properties = json!({ "extracted_text": true });
        merge_primary_skip_handlers(&mut properties, &["metadata".to_string()]);
        assert_eq!(
            properties["primary_skip_handlers"],
            json!(["metadata"])
        );
    }
}
