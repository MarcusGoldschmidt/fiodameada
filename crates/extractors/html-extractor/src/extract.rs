use bytes::Bytes;
use meada_core::{
    ArtifactGroup, ArtifactValue, HtmlDocumentValue, HtmlExtractorConfig, HtmlLinkEntry,
    HtmlMetaEntry, charset_from_mime, decode_text, primary_handler,
};
use meada_extractor::{ArtifactSpec, DerivedEvidenceSpec, ExtractorError, ExtractorSession};
use scraper::{ElementRef, Html, Node, Selector};
use serde_json::json;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedHtml {
    pub title: Option<String>,
    pub meta: Vec<HtmlMetaEntry>,
    pub links: Vec<HtmlLinkEntry>,
    pub text: String,
}

pub fn parse_html(bytes: &[u8], mime: Option<&str>) -> Result<ParsedHtml, ExtractorError> {
    let declared_encoding = mime.and_then(charset_from_mime);
    let html = decode_text(bytes, declared_encoding).ok_or_else(|| {
        meada_extractor::SkipReason::NotApplicable {
            reason: "HTML is not decodable text".to_string(),
        }
    })?;

    let document = Html::parse_document(&html);
    let title = document
        .select(&Selector::parse("title").expect("valid title selector"))
        .next()
        .map(|element| normalize_whitespace(&element.text().collect::<String>()))
        .filter(|value| !value.is_empty());

    let meta: Vec<HtmlMetaEntry> = document
        .select(&Selector::parse("meta").expect("valid meta selector"))
        .filter_map(|element| {
            let name = element.value().attr("name").map(str::to_string);
            let property = element.value().attr("property").map(str::to_string);
            let content = element.value().attr("content")?;
            if name.is_none() && property.is_none() {
                return None;
            }
            Some(HtmlMetaEntry {
                name,
                property,
                content: content.to_string(),
            })
        })
        .collect();

    let links: Vec<HtmlLinkEntry> = document
        .select(&Selector::parse("a[href]").expect("valid link selector"))
        .filter_map(|element| {
            let href = element.value().attr("href")?.trim();
            if href.is_empty() {
                return None;
            }
            Some(HtmlLinkEntry {
                href: href.to_string(),
                text: normalize_whitespace(&element.text().collect::<String>()),
            })
        })
        .collect();

    let text = document
        .select(&Selector::parse("body").expect("valid body selector"))
        .next()
        .map(element_visible_text)
        .unwrap_or_default();

    let text = normalize_whitespace(&text);
    if title.is_none() && meta.is_empty() && links.is_empty() && text.is_empty() {
        return Err(meada_extractor::SkipReason::EmptyContent.into());
    }

    Ok(ParsedHtml {
        title,
        meta,
        links,
        text,
    })
}

fn element_visible_text(element: ElementRef<'_>) -> String {
    let tag = element.value().name();
    if matches!(tag, "script" | "style" | "noscript") {
        return String::new();
    }

    let mut parts = Vec::new();
    for child in element.children() {
        match child.value() {
            Node::Text(text) => {
                let value = text.trim();
                if !value.is_empty() {
                    parts.push(value.to_string());
                }
            }
            Node::Element(_) => {
                if let Some(child_element) = ElementRef::wrap(child) {
                    let nested = element_visible_text(child_element);
                    if !nested.is_empty() {
                        parts.push(nested);
                    }
                }
            }
            _ => {}
        }
    }

    parts.join(" ")
}

fn normalize_whitespace(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub async fn emit_html_outputs(
    session: &mut dyn ExtractorSession,
    parsed: &ParsedHtml,
    config: &HtmlExtractorConfig,
) -> Result<bool, ExtractorError> {
    let mut emitted = false;

    if config.extract_structure {
        let spec = ArtifactSpec {
            id: "document".to_string(),
            artifact_group: ArtifactGroup::new("HTML"),
            value: ArtifactValue::html_document(HtmlDocumentValue {
                title: parsed.title.clone(),
                meta: parsed.meta.clone(),
                links: parsed.links.clone(),
            }),
            content_type: None,
        };

        session
            .add_artifact_value(spec)
            .await
            .map_err(|err| meada_extractor::RetryableReason::TempIo {
                message: err.to_string(),
            })
            .map_err(ExtractorError::Retryable)?;
        emitted = true;
    }

    if config.extract_text {
        let text = parsed.text.trim();
        if !text.is_empty() {
            let spec = DerivedEvidenceSpec {
                id: "text".to_string(),
                content_type: Some("text/plain; charset=utf-8".to_string()),
                skip_primary_handlers: vec![primary_handler::METADATA.to_string()],
                properties: json!({
                    "source_extractor": "html",
                    "title": parsed.title,
                }),
            };

            session
                .add_evidence(spec, Bytes::from(text.as_bytes().to_vec()))
                .await
                .map_err(|err| meada_extractor::RetryableReason::TempIo {
                    message: err.to_string(),
                })
                .map_err(ExtractorError::Retryable)?;
            emitted = true;
        }
    }

    Ok(emitted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_html_strips_script_text_and_keeps_body() {
        let html = br#"<html><head><title>Report</title><meta name="author" content="Jane"></head>
<body><script>123.456.789-09</script><p>Contact cpf 987.654.321-00</p>
<a href="/docs/a.pdf">Download</a></body></html>"#;

        let parsed = parse_html(html, Some("text/html; charset=utf-8")).unwrap();
        assert_eq!(parsed.title.as_deref(), Some("Report"));
        assert_eq!(parsed.meta.len(), 1);
        assert_eq!(parsed.meta[0].name.as_deref(), Some("author"));
        assert_eq!(parsed.links.len(), 1);
        assert_eq!(parsed.links[0].href, "/docs/a.pdf");
        assert!(!parsed.text.contains("123.456.789-09"));
        assert!(parsed.text.contains("987.654.321-00"));
    }

    #[test]
    fn parse_html_empty_document_is_skipped() {
        let err = parse_html(b"<html></html>", Some("text/html")).unwrap_err();
        assert!(matches!(
            err,
            ExtractorError::Skipped(meada_extractor::SkipReason::EmptyContent)
        ));
    }
}
