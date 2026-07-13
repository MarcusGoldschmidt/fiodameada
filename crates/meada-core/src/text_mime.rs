/// Strips MIME parameters (e.g. `text/plain; charset=utf-8` → `text/plain`).
pub fn normalize_mime(mime: &str) -> &str {
    mime.split(';').next().unwrap_or(mime).trim()
}

/// Returns the `charset` parameter from a MIME type, if present.
pub fn charset_from_mime(mime: &str) -> Option<&str> {
    mime.split(';').skip(1).find_map(|part| {
        let part = part.trim();
        part.strip_prefix("charset=").map(str::trim)
    })
}

/// Returns true when evidence content should be treated as readable text for FTS and extractors.
pub fn is_text_mime(mime: &str) -> bool {
    let mime = normalize_mime(mime);
    mime.starts_with("text/")
        || matches!(
            mime,
            "application/json"
                | "application/xml"
                | "text/xml"
                | "application/javascript"
                | "application/ecmascript"
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_mime_strips_charset() {
        assert_eq!(normalize_mime("text/plain; charset=utf-8"), "text/plain");
    }

    #[test]
    fn charset_from_mime_reads_parameter() {
        assert_eq!(
            charset_from_mime("text/plain; charset=utf-8"),
            Some("utf-8")
        );
    }

    #[test]
    fn is_text_mime_accepts_text_family_with_charset() {
        assert!(is_text_mime("text/plain; charset=utf-8"));
        assert!(is_text_mime("text/html"));
        assert!(is_text_mime("application/json"));
        assert!(!is_text_mime("application/pdf"));
        assert!(!is_text_mime("image/png"));
    }
}
