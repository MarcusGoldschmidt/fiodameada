use crate::text_mime::normalize_mime;

pub const MIME_XLSX: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
pub const MIME_ODS: &str = "application/vnd.oasis.opendocument.spreadsheet";
pub const MIME_CSV: &str = "text/csv";
pub const MIME_DOCX: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
pub const MIME_ODT: &str = "application/vnd.oasis.opendocument.text";

/// Returns a specific MIME when the extension maps to spreadsheet or office document formats.
pub fn office_mime_from_extension(extension: &str) -> Option<&'static str> {
    let ext = extension.to_ascii_lowercase();
    match ext.as_str() {
        "xlsx" | "xlsm" => Some(MIME_XLSX),
        "ods" => Some(MIME_ODS),
        "csv" => Some(MIME_CSV),
        "docx" => Some(MIME_DOCX),
        "odt" => Some(MIME_ODT),
        _ => None,
    }
}

pub fn is_spreadsheet_mime(mime: &str) -> bool {
    let mime = normalize_mime(mime);
    matches!(mime, MIME_XLSX | MIME_ODS | MIME_CSV)
}

pub fn is_office_document_mime(mime: &str) -> bool {
    let mime = normalize_mime(mime);
    matches!(mime, MIME_DOCX | MIME_ODT)
}

pub fn is_office_container_extension(extension: &str) -> bool {
    office_mime_from_extension(extension).is_some()
}

pub fn extension_from_source_key(source_key: &str) -> Option<String> {
    let name = source_key.rsplit('/').next().unwrap_or(source_key);
    name.rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn office_mime_from_extension_maps_spreadsheet_and_document_types() {
        assert_eq!(office_mime_from_extension("xlsx"), Some(MIME_XLSX));
        assert_eq!(office_mime_from_extension("ods"), Some(MIME_ODS));
        assert_eq!(office_mime_from_extension("csv"), Some(MIME_CSV));
        assert_eq!(office_mime_from_extension("docx"), Some(MIME_DOCX));
        assert_eq!(office_mime_from_extension("odt"), Some(MIME_ODT));
        assert_eq!(office_mime_from_extension("zip"), None);
    }

    #[test]
    fn is_spreadsheet_mime_accepts_charset_parameter() {
        assert!(is_spreadsheet_mime("text/csv; charset=utf-8"));
        assert!(!is_spreadsheet_mime("application/zip"));
    }

    #[test]
    fn is_office_document_mime_accepts_docx_and_odt() {
        assert!(is_office_document_mime(MIME_DOCX));
        assert!(is_office_document_mime(MIME_ODT));
        assert!(!is_office_document_mime(MIME_XLSX));
    }
}
