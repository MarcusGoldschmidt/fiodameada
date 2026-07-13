use crate::error::ArchiveError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Zip,
    Tar,
    TarGz,
    TarBz2,
    TarXz,
    Gzip,
    SevenZ,
    Rar,
}

impl Format {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Zip => "zip",
            Self::Tar => "tar",
            Self::TarGz => "tar.gz",
            Self::TarBz2 => "tar.bz2",
            Self::TarXz => "tar.xz",
            Self::Gzip => "gzip",
            Self::SevenZ => "7z",
            Self::Rar => "rar",
        }
    }
}

pub fn sniff_format(bytes: &[u8]) -> Option<Format> {
    if bytes.starts_with(b"PK\x03\x04")
        || bytes.starts_with(b"PK\x05\x06")
        || bytes.starts_with(b"PK\x07\x08")
    {
        return Some(Format::Zip);
    }
    if bytes.starts_with(b"\x1f\x8b") {
        return None;
    }
    if bytes.starts_with(b"BZh") {
        return None;
    }
    if bytes.starts_with(b"\xfd7zXZ\x00") {
        return None;
    }
    if bytes.len() >= 6 && bytes.starts_with(b"7z\xbc\xaf\x27\x1c") {
        return Some(Format::SevenZ);
    }
    if bytes.starts_with(b"Rar!\x1a\x07") {
        return Some(Format::Rar);
    }
    if bytes.len() >= 263 && is_ustar(bytes) {
        return Some(Format::Tar);
    }
    None
}

fn is_ustar(bytes: &[u8]) -> bool {
    bytes.len() >= 263
        && (&bytes[257..262] == b"ustar" || &bytes[257..265] == b"ustar\x00")
}

pub fn format_from_extension(extension: &str) -> Option<Format> {
    let ext = extension.to_ascii_lowercase();
    match ext.as_str() {
        "zip" => Some(Format::Zip),
        "tar" => Some(Format::Tar),
        "tgz" | "tar.gz" => Some(Format::TarGz),
        "tbz2" | "tar.bz2" => Some(Format::TarBz2),
        "txz" | "tar.xz" => Some(Format::TarXz),
        "gz" => Some(Format::Gzip),
        "bz2" => None,
        "xz" => None,
        "7z" => Some(Format::SevenZ),
        "rar" => Some(Format::Rar),
        _ => None,
    }
}

pub fn format_from_mime(mime: &str) -> Option<Format> {
    match mime {
        "application/zip" | "application/x-zip-compressed" => Some(Format::Zip),
        "application/x-tar" => Some(Format::Tar),
        "application/gzip" | "application/x-gzip" => Some(Format::Gzip),
        "application/x-bzip2" => Some(Format::TarBz2),
        "application/x-xz" => Some(Format::TarXz),
        "application/x-7z-compressed" => Some(Format::SevenZ),
        "application/vnd.rar" | "application/x-rar-compressed" => Some(Format::Rar),
        _ => None,
    }
}

pub fn extension_from_source_key(source_key: &str) -> Option<String> {
    let name = source_key.rsplit('/').next().unwrap_or(source_key);
    let lower = name.to_ascii_lowercase();

    for suffix in ["tar.gz", "tar.bz2", "tar.xz"] {
        if lower.ends_with(suffix) {
            return Some(suffix.to_string());
        }
    }

    name.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase())
}

pub fn detect_format(
    bytes: &[u8],
    extension: Option<&str>,
    mime: Option<&str>,
    source_key: &str,
) -> Result<Format, ArchiveError> {
    if let Some(format) = sniff_format(bytes) {
        return Ok(resolve_gzip_family(bytes, format, extension, source_key));
    }

    if let Some(mime) = mime.and_then(format_from_mime) {
        return Ok(resolve_gzip_family(bytes, mime, extension, source_key));
    }

    let ext = extension
        .map(str::to_string)
        .or_else(|| extension_from_source_key(source_key));

    if let Some(ext) = ext.as_deref() {
        if let Some(format) = format_from_extension(ext) {
            return Ok(resolve_gzip_family(bytes, format, Some(ext), source_key));
        }
        if ext == "bz2" {
            return Ok(if looks_like_tar_bz2_name(source_key) {
                Format::TarBz2
            } else {
                Format::TarBz2
            });
        }
        if ext == "xz" {
            return Ok(Format::TarXz);
        }
    }

    if bytes.starts_with(b"\x1f\x8b") {
        return Ok(resolve_gzip_magic(bytes, extension, source_key));
    }
    if bytes.starts_with(b"BZh") {
        return Ok(Format::TarBz2);
    }
    if bytes.starts_with(b"\xfd7zXZ\x00") {
        return Ok(Format::TarXz);
    }

    Err(ArchiveError::skip("unsupported archive format"))
}

fn looks_like_tar_bz2_name(source_key: &str) -> bool {
    let lower = source_key.to_ascii_lowercase();
    lower.ends_with(".tar.bz2") || lower.ends_with(".tbz2")
}

fn resolve_gzip_family(
    bytes: &[u8],
    format: Format,
    extension: Option<&str>,
    source_key: &str,
) -> Format {
    if format == Format::Gzip || bytes.starts_with(b"\x1f\x8b") {
        return resolve_gzip_magic(bytes, extension, source_key);
    }
    format
}

fn resolve_gzip_magic(
    bytes: &[u8],
    extension: Option<&str>,
    source_key: &str,
) -> Format {
    if let Some(ext) = extension {
        if let Some(format) = format_from_extension(ext) {
            if format != Format::Gzip {
                return format;
            }
        }
    }

    let lower = source_key.to_ascii_lowercase();
    if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        return Format::TarGz;
    }
    if lower.ends_with(".tar.bz2") || lower.ends_with(".tbz2") {
        return Format::TarBz2;
    }
    if lower.ends_with(".tar.xz") || lower.ends_with(".txz") {
        return Format::TarXz;
    }

    if is_tar_inside_gzip(bytes) {
        Format::TarGz
    } else {
        Format::Gzip
    }
}

fn is_tar_inside_gzip(bytes: &[u8]) -> bool {
    use std::io::Read;

    let mut decoder = flate2::read::GzDecoder::new(bytes);
    let mut header = [0u8; 512];
    match decoder.read_exact(&mut header) {
        Ok(()) => header[257..262] == *b"ustar" || &header[257..265] == b"ustar\x00",
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniff_zip_magic() {
        assert_eq!(sniff_format(b"PK\x03\x04"), Some(Format::Zip));
    }

    #[test]
    fn sniff_7z_magic() {
        assert_eq!(
            sniff_format(b"7z\xbc\xaf\x27\x1c\x00\x00"),
            Some(Format::SevenZ)
        );
    }

    #[test]
    fn extension_maps_tar_gz() {
        assert_eq!(format_from_extension("tgz"), Some(Format::TarGz));
    }
}
