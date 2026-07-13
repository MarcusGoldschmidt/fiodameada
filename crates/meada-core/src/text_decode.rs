use chardetng::EncodingDetector;
use encoding_rs::Encoding;

use crate::text_mime::{charset_from_mime, is_text_mime};

pub fn decode_text(bytes: &[u8], declared_encoding: Option<&str>) -> Option<String> {
    if let Some(encoding_name) = declared_encoding {
        if let Some(encoding) = Encoding::for_label(encoding_name.as_bytes()) {
            let (decoded, _, had_errors) = encoding.decode(bytes);
            if !had_errors {
                return Some(decoded.into_owned());
            }
        }
    }

    if let Some(text) = decode_utf8_with_bom(bytes) {
        return Some(text);
    }

    let mut detector = EncodingDetector::new();
    detector.feed(bytes, true);
    let encoding = detector.guess(None, true);
    let (decoded, _, had_errors) = encoding.decode(bytes);
    if had_errors {
        return None;
    }
    Some(decoded.into_owned())
}

fn decode_utf8_with_bom(bytes: &[u8]) -> Option<String> {
    let content = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    std::str::from_utf8(content)
        .ok()
        .map(str::to_string)
}

pub fn is_probably_binary(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return true;
    }
    if bytes.contains(&0) {
        return true;
    }
    let sample_len = bytes.len().min(512);
    let printable = bytes[..sample_len]
        .iter()
        .filter(|byte| byte.is_ascii_graphic() || byte.is_ascii_whitespace())
        .count();
    printable * 100 / sample_len < 80
}

/// Decodes indexable body text when MIME and content qualify as readable text.
pub fn extract_indexable_body_text(
    mime: Option<&str>,
    properties: &serde_json::Value,
    bytes: &[u8],
) -> Option<String> {
    let mime = mime?;
    if !is_text_mime(mime) || is_probably_binary(bytes) {
        return None;
    }
    let declared_encoding = properties
        .get("encoding")
        .and_then(|value| value.as_str())
        .or_else(|| charset_from_mime(mime));
    decode_text(bytes, declared_encoding)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_utf8_text() {
        assert_eq!(
            decode_text(b"hello world", None).as_deref(),
            Some("hello world")
        );
    }

    #[test]
    fn decodes_utf8_bom() {
        assert_eq!(
            decode_text(&[0xEF, 0xBB, 0xBF, b'h', b'i'], None).as_deref(),
            Some("hi")
        );
    }

    #[test]
    fn extract_indexable_body_text_skips_binary_mime() {
        assert!(extract_indexable_body_text(
            Some("application/pdf"),
            &serde_json::json!({}),
            b"hello"
        )
        .is_none());
    }

    #[test]
    fn extract_indexable_body_text_includes_plain_text() {
        assert_eq!(
            extract_indexable_body_text(
                Some("text/plain; charset=utf-8"),
                &serde_json::json!({}),
                b"contract terms"
            )
            .as_deref(),
            Some("contract terms")
        );
    }
}
