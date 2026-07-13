use std::collections::HashMap;
use std::path::Path;

use exiftool_rs::{Error as ExifToolError, ExifTool};
use meada_extractor::{FatalReason, MetadataTagEntry, MetadataValue, SkipReason};
use meada_extractor::ExtractorError;

pub fn extract_metadata_from_bytes(
    bytes: &[u8],
    source_key: &str,
) -> Result<MetadataValue, ExtractorError> {
    let et = ExifTool::new();
    let tags = et
        .extract_info_from_bytes(bytes, Path::new(source_key))
        .map_err(map_exiftool_error)?;
    Ok(tags_from_exiftool(tags))
}

pub fn extract_metadata_from_path(path: &Path) -> Result<MetadataValue, ExtractorError> {
    let et = ExifTool::new();
    let tags = et.extract_info(path).map_err(map_exiftool_error)?;
    Ok(tags_from_exiftool(tags))
}

fn should_skip_tag(print_value: &str) -> bool {
    print_value.is_empty()
        || print_value.starts_with("(Binary")
        || print_value.starts_with("(Undefined")
}

fn tags_from_exiftool(tags: Vec<exiftool_rs::Tag>) -> MetadataValue {
    let mut map = HashMap::new();
    for tag in tags {
        if should_skip_tag(&tag.print_value) {
            continue;
        }
        map.insert(
            tag.name.clone(),
            MetadataTagEntry {
                value: tag.print_value,
                group: tag.group.family0,
            },
        );
    }
    MetadataValue { tags: map }
}

fn map_exiftool_error(err: ExifToolError) -> ExtractorError {
    match err {
        ExifToolError::UnsupportedFileType(reason) => ExtractorError::Skipped(SkipReason::NotApplicable {
            reason,
        }),
        other => {
            let message = other.to_string();
            let lower = message.to_ascii_lowercase();
            if lower.contains("password") || lower.contains("encrypt") {
                return ExtractorError::Skipped(SkipReason::NotApplicable {
                    reason: "encrypted file".to_string(),
                });
            }
            if lower.contains("corrupt") || lower.contains("invalid") {
                return ExtractorError::Fatal(FatalReason::CorruptContent { message });
            }
            ExtractorError::Fatal(FatalReason::ParseError { message })
        }
    }
}
