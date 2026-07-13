use lopdf::Document;

pub fn extract_text(bytes: &[u8]) -> Option<(String, u32)> {
    let text = pdf_extract::extract_text_from_mem(bytes).ok()?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }

    let page_count = Document::load_mem(bytes)
        .ok()
        .map(|doc| doc.get_pages().len() as u32)
        .unwrap_or(0);

    Some((text, page_count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_none_for_invalid_pdf() {
        assert!(extract_text(b"not a pdf").is_none());
    }
}
