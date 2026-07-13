use std::io::Cursor;

use image::ImageFormat;
use lopdf::{Document, Object, Stream};

#[derive(Debug, Clone)]
pub struct ExtractedImage {
    pub data: Vec<u8>,
    pub content_type: String,
    pub image_index: usize,
    pub page: Option<u32>,
    pub pdf_filter: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

pub fn extract_images(bytes: &[u8]) -> Vec<ExtractedImage> {
    let Ok(doc) = Document::load_mem(bytes) else {
        return Vec::new();
    };

    let mut images = Vec::new();
    let mut index = 0usize;

    for object in doc.objects.values() {
        let Object::Stream(stream) = object else {
            continue;
        };

        let Some(image) = decode_image_stream(stream, index) else {
            continue;
        };

        images.push(image);
        index += 1;
    }

    images
}

// TODO: suportar outros filtros de imagem (JPXDecode, CCITTFaxDecode, RunLengthDecode, etc.)
fn decode_image_stream(stream: &Stream, image_index: usize) -> Option<ExtractedImage> {
    let subtype = stream
        .dict
        .get(b"Subtype")
        .ok()
        .and_then(|obj| obj.as_name().ok());
    if subtype != Some(b"Image") {
        return None;
    }

    let width = stream.dict.get(b"Width").ok().and_then(as_u32);
    let height = stream.dict.get(b"Height").ok().and_then(as_u32);
    let filter = primary_filter_name(stream);
    let pdf_filter = filter.clone();

    let (data, content_type) = match filter.as_deref() {
        // DCTDecode (JPEG): lopdf::Stream::decompressed_content() não implementa este
        // filtro (retorna Unimplemented). No PDF, streams DCTDecode já carregam o bitstream
        // JPEG em stream.content — não há etapa de descompressão adicional.
        Some("DCTDecode") => {
            let data = stream.content.clone();
            (data, "image/jpeg".to_string())
        }
        Some("FlateDecode") => {
            let width = width?;
            let height = height?;
            let data = stream.decompressed_content().ok()?;
            let png = flate_rgb_to_png(&data, width, height)?;
            (png, "image/png".to_string())
        }
        _ => return None,
    };

    Some(ExtractedImage {
        data,
        content_type,
        image_index,
        page: None,
        pdf_filter,
        width,
        height,
    })
}

fn primary_filter_name(stream: &Stream) -> Option<String> {
    let filter = stream.dict.get(b"Filter").ok()?;
    match filter {
        Object::Name(name) => Some(String::from_utf8_lossy(name).into_owned()),
        Object::Array(items) => items.first().and_then(|item| {
            item.as_name()
                .ok()
                .map(|name| String::from_utf8_lossy(name).into_owned())
        }),
        _ => None,
    }
}

fn as_u32(object: &Object) -> Option<u32> {
    match object {
        Object::Integer(value) => u32::try_from(*value).ok(),
        Object::Real(value) => Some(*value as u32),
        _ => None,
    }
}

fn flate_rgb_to_png(data: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let expected = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(3)?;
    if data.len() < expected {
        return None;
    }

    let image = image::RgbImage::from_raw(width, height, data[..expected].to_vec())?;
    let mut output = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut output), ImageFormat::Png)
        .ok()?;
    Some(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_empty_for_invalid_pdf() {
        assert!(extract_images(b"not a pdf").is_empty());
    }

    #[test]
    fn extracts_jpeg_from_with_image_fixture() {
        let pdf = include_bytes!("../tests/fixtures/with_image.pdf");
        let images = extract_images(pdf);

        assert_eq!(images.len(), 1);
        assert_eq!(images[0].content_type, "image/jpeg");
        assert!(images[0].data.starts_with(&[0xFF, 0xD8]));
    }
}
