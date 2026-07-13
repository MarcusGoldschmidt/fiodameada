use std::io::{Cursor, Read};

use meada_extractor::ExtractorError;
use quick_xml::events::Event;
use quick_xml::{Reader, name::QName};
use zip::ZipArchive;

pub fn parse_odt(bytes: &[u8]) -> Result<(Option<String>, Vec<String>), ExtractorError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|err| {
        meada_extractor::FatalReason::CorruptContent {
            message: err.to_string(),
        }
    })?;

    let meta_xml = read_zip_entry(&mut archive, "meta.xml").ok();
    let title = meta_xml.as_deref().and_then(extract_dc_title);

    let content_xml = read_zip_entry(&mut archive, "content.xml").map_err(|err| {
        meada_extractor::FatalReason::CorruptContent {
            message: err.to_string(),
        }
    })?;

    let paragraphs = extract_odt_paragraphs(&content_xml)?;
    Ok((title, paragraphs))
}

fn read_zip_entry(archive: &mut ZipArchive<Cursor<&[u8]>>, path: &str) -> Result<Vec<u8>, String> {
    let mut file = archive.by_name(path).map_err(|err| err.to_string())?;
    let mut buffer = Vec::new();
    file.read_to_end(&mut buffer)
        .map_err(|err| err.to_string())?;
    Ok(buffer)
}

fn extract_dc_title(xml: &[u8]) -> Option<String> {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(true);
    let mut buf = Vec::new();
    let mut in_title = false;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) if is_local_tag(&e, b"title") => in_title = true,
            Ok(Event::Text(text)) if in_title => {
                return text
                    .unescape()
                    .ok()
                    .map(|value| value.trim().to_string())
                    .filter(|value| !value.is_empty());
            }
            Ok(Event::End(e)) if local_name_is(e.name(), b"title") => return None,
            Ok(Event::Eof) => return None,
            Err(_) => return None,
            _ => {}
        }
        buf.clear();
    }
}

fn extract_odt_paragraphs(xml: &[u8]) -> Result<Vec<String>, ExtractorError> {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(true);
    let mut buf = Vec::new();
    let mut paragraphs = Vec::new();
    let mut current = String::new();
    let mut in_block = false;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) if is_local_tag(&e, b"p") || is_local_tag(&e, b"h") => {
                in_block = true;
                current.clear();
            }
            Ok(Event::Text(text)) if in_block => {
                if let Ok(value) = text.unescape() {
                    current.push_str(&value);
                }
            }
            Ok(Event::End(e)) if local_name_is(e.name(), b"p") || local_name_is(e.name(), b"h") => {
                in_block = false;
                let paragraph = normalize_whitespace(&current);
                if !paragraph.is_empty() {
                    paragraphs.push(paragraph);
                }
                current.clear();
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(meada_extractor::FatalReason::CorruptContent {
                    message: err.to_string(),
                }
                .into());
            }
            _ => {}
        }
        buf.clear();
    }

    Ok(paragraphs)
}

fn local_name_is(name: QName<'_>, local: &[u8]) -> bool {
    name.local_name().as_ref() == local
}

fn is_local_tag(event: &quick_xml::events::BytesStart<'_>, local: &[u8]) -> bool {
    local_name_is(event.name(), local)
}

fn normalize_whitespace(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::{ZipWriter, write::FileOptions};

    fn build_odt(content_xml: &str) -> Vec<u8> {
        let mut buffer = Vec::new();
        {
            let mut zip = ZipWriter::new(Cursor::new(&mut buffer));
            let options: FileOptions<'_, ()> = SimpleFileOptions::default();
            zip.start_file("content.xml", options).unwrap();
            zip.write_all(content_xml.as_bytes()).unwrap();
            zip.finish().unwrap();
        }
        buffer
    }

    #[test]
    fn parse_odt_extracts_paragraphs() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document-content xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0">
  <office:body>
    <office:text>
      <text:p>Contact cpf 987.654.321-00</text:p>
    </office:text>
  </office:body>
</office:document-content>"#;
        let bytes = build_odt(xml);
        let (_, paragraphs) = parse_odt(&bytes).unwrap();
        assert_eq!(paragraphs.len(), 1);
        assert!(paragraphs[0].contains("987.654.321-00"));
    }
}
