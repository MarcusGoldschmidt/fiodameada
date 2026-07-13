use std::borrow::Cow;
use std::cell::OnceCell;

use bytes::Bytes;
use scraper::{ElementRef, Html, Selector};

use super::state::ScrapedElement;

pub struct StoredResponse {
    pub url: String,
    pub status: u16,
    pub content_type: Option<String>,
    body: Bytes,
    parsed_html: OnceCell<Html>,
}

impl StoredResponse {
    pub fn new(
        url: String,
        status: u16,
        content_type: Option<String>,
        body: Bytes,
    ) -> Self {
        Self {
            url,
            status,
            content_type,
            body,
            parsed_html: OnceCell::new(),
        }
    }

    pub fn bytes(&self) -> &Bytes {
        &self.body
    }

    pub fn text(&self) -> Result<String, String> {
        String::from_utf8(self.body.to_vec())
            .map_err(|e| format!("response is not valid utf-8: {e}"))
    }

    pub fn json(&self) -> Result<serde_json::Value, String> {
        let text = self.text()?;
        serde_json::from_str(&text).map_err(|error| error.to_string())
    }

    fn html_root(&self) -> Result<&Html, String> {
        if let Some(html) = self.parsed_html.get() {
            return Ok(html);
        }

        let text = self.text()?;
        Ok(self.parsed_html.get_or_init(|| Html::parse_document(&text)))
    }

    pub fn select(&self, selector: &str) -> Result<Vec<ScrapedElement>, String> {
        let selector = Selector::parse(selector).map_err(|e| e.to_string())?;
        Ok(self
            .html_root()?
            .select(&selector)
            .map(element_to_scraped)
            .collect())
    }

    pub fn select_one(&self, selector: &str) -> Result<Option<ScrapedElement>, String> {
        let selector = Selector::parse(selector).map_err(|e| e.to_string())?;
        Ok(self
            .html_root()?
            .select(&selector)
            .next()
            .map(element_to_scraped))
    }
}

pub fn select_fragment(html: &str, selector: &str) -> Result<Vec<ScrapedElement>, String> {
    let selector = Selector::parse(selector).map_err(|e| e.to_string())?;
    let fragment = Html::parse_fragment(&wrap_fragment(html));
    Ok(fragment
        .select(&selector)
        .map(element_to_scraped)
        .collect())
}

pub fn select_one_fragment(html: &str, selector: &str) -> Result<Option<ScrapedElement>, String> {
    let selector = Selector::parse(selector).map_err(|e| e.to_string())?;
    let fragment = Html::parse_fragment(&wrap_fragment(html));
    Ok(fragment.select(&selector).next().map(element_to_scraped))
}

fn wrap_fragment(html: &str) -> Cow<'_, str> {
    let Some(tag) = opening_tag(html) else {
        return Cow::Borrowed(html);
    };

    if tag.eq_ignore_ascii_case("tr") {
        return Cow::Owned(format!("<table><tbody>{html}</tbody></table>"));
    }
    if tag.eq_ignore_ascii_case("td") || tag.eq_ignore_ascii_case("th") {
        return Cow::Owned(format!("<table><tbody><tr>{html}</tr></tbody></table>"));
    }
    if tag.eq_ignore_ascii_case("thead")
        || tag.eq_ignore_ascii_case("tbody")
        || tag.eq_ignore_ascii_case("tfoot")
        || tag.eq_ignore_ascii_case("caption")
        || tag.eq_ignore_ascii_case("colgroup")
    {
        return Cow::Owned(format!("<table>{html}</table>"));
    }

    Cow::Borrowed(html)
}

fn opening_tag(html: &str) -> Option<&str> {
    let html = html.trim_start();
    if !html.starts_with('<') {
        return None;
    }

    let rest = &html[1..];
    let end = rest
        .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
        .unwrap_or(rest.len());
    let tag = &rest[..end];
    if tag.is_empty() || tag.starts_with('!') {
        return None;
    }

    Some(tag)
}

fn element_to_scraped(element: ElementRef<'_>) -> ScrapedElement {
    let tag = element.value().name().to_string();
    let text = element.text().collect::<Vec<_>>().join("").trim().to_string();
    let html = element.html();
    let attributes = element
        .value()
        .attrs()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();

    ScrapedElement {
        tag,
        text,
        html,
        attributes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_elements_from_html() {
        let doc = StoredResponse::new(
            "https://example.com".to_string(),
            200,
            Some("text/html".to_string()),
            Bytes::from_static(
                br#"<html><body><h1 id="title">Hello</h1><a class="item" href="/a">A</a></body></html>"#,
            ),
        );

        let titles = doc.select("h1").unwrap();
        assert_eq!(titles.len(), 1);
        assert_eq!(titles[0].text, "Hello");
        assert_eq!(titles[0].attributes.get("id"), Some(&"title".to_string()));

        let links = doc.select("a.item").unwrap();
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].attr("href"), Some("/a".to_string()));

        let missing = doc.select_one("missing").unwrap();
        assert!(missing.is_none());
    }

    #[test]
    fn parses_json_body() {
        let doc = StoredResponse::new(
            "https://example.com/api".to_string(),
            200,
            Some("application/json".to_string()),
            Bytes::from_static(br#"{"items":[{"id":1}]}"#),
        );

        let json = doc.json().unwrap();
        assert_eq!(json["items"][0]["id"], 1);
    }

    #[test]
    fn stores_binary_body() {
        let pdf = Bytes::from(vec![0xff, 0xfe, 0x00, 0x01]);
        let doc = StoredResponse::new(
            "https://example.com/doc.pdf".to_string(),
            200,
            Some("application/pdf".to_string()),
            pdf.clone(),
        );

        assert_eq!(doc.bytes(), &pdf);
        assert!(doc.text().is_err());
    }

    #[test]
    fn selects_from_fragment() {
        let row = r#"<tr><td>Cell</td><td><a href="/link">Go</a></td></tr>"#;
        let cells = select_fragment(row, "td").unwrap();
        assert_eq!(cells.len(), 2);
        assert_eq!(cells[0].text, "Cell");
    }

    #[test]
    fn selects_descendants_from_div_fragment() {
        let container = r#"<div id="root"><div class="div-zebra"><div class="sf-texto-materia">Item</div></div></div>"#;
        let items = select_fragment(container, ".div-zebra > .sf-texto-materia").unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].text, "Item");
    }
}
