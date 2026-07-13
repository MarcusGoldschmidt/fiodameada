use std::io::{Cursor, Read};

use meada_extractor::ExtractorError;
use quick_xml::events::Event;
use quick_xml::{Reader, name::QName};
use zip::ZipArchive;

pub fn parse_docx(bytes: &[u8]) -> Result<(Option<String>, Vec<String>), ExtractorError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|err| {
        meada_extractor::FatalReason::CorruptContent {
            message: err.to_string(),
        }
    })?;

    let title = read_zip_entry(&mut archive, "docProps/core.xml")
        .ok()
        .and_then(|xml| extract_dc_title(&xml));

    let document_xml = read_zip_entry(&mut archive, "word/document.xml").map_err(|err| {
        meada_extractor::FatalReason::CorruptContent {
            message: err.to_string(),
        }
    })?;

    let paragraphs = extract_docx_paragraphs(&document_xml)?;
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

fn extract_docx_paragraphs(xml: &[u8]) -> Result<Vec<String>, ExtractorError> {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(true);
    let mut buf = Vec::new();
    let mut paragraphs = Vec::new();
    let mut current = String::new();
    let mut in_paragraph = false;
    let mut in_text = false;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                if is_local_tag(&e, b"p") {
                    in_paragraph = true;
                    current.clear();
                } else if in_paragraph && is_local_tag(&e, b"t") {
                    in_text = true;
                }
            }
            Ok(Event::Text(text)) if in_paragraph && in_text => {
                if let Ok(value) = text.unescape() {
                    current.push_str(&value);
                }
            }
            Ok(Event::End(e)) => {
                if local_name_is(e.name(), b"t") {
                    in_text = false;
                } else if local_name_is(e.name(), b"p") {
                    in_paragraph = false;
                    in_text = false;
                    let paragraph = normalize_whitespace(&current);
                    if !paragraph.is_empty() {
                        paragraphs.push(paragraph);
                    }
                    current.clear();
                }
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

    fn build_docx(document_xml: &str) -> Vec<u8> {
        let mut buffer = Vec::new();
        {
            let mut zip = ZipWriter::new(Cursor::new(&mut buffer));
            let options: FileOptions<'_, ()> = SimpleFileOptions::default();
            zip.start_file("word/document.xml", options).unwrap();
            zip.write_all(document_xml.as_bytes()).unwrap();
            zip.finish().unwrap();
        }
        buffer
    }

    #[test]
    fn parse_docx_extracts_paragraphs() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    <w:p><w:r><w:t>Contact cpf 987.654.321-00</w:t></w:r></w:p>
  </w:body>
</w:document>"#;
        let bytes = build_docx(xml);
        let (_, paragraphs) = parse_docx(&bytes).unwrap();
        assert_eq!(paragraphs.len(), 1);
        assert!(paragraphs[0].contains("987.654.321-00"));
    }
}
