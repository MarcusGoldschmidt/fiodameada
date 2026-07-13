use std::io::Read;

use crate::entry::ExtractedEntry;
use crate::error::ArchiveError;
use crate::format::Format;
use crate::limits::Limits;
use crate::path::sanitize_archive_path;

pub fn extract_tar_variant(
    bytes: &[u8],
    format: Format,
    limits: &Limits,
) -> Result<Vec<ExtractedEntry>, ArchiveError> {
    let reader: Box<dyn Read> = match format {
        Format::Tar => Box::new(std::io::Cursor::new(bytes)),
        Format::TarGz => Box::new(flate2::read::GzDecoder::new(bytes)),
        Format::TarBz2 => Box::new(bzip2::read::BzDecoder::new(bytes)),
        Format::TarXz => Box::new(xz2::read::XzDecoder::new(bytes)),
        _ => return Err(ArchiveError::skip("not a tar archive")),
    };

    let mut archive = tar::Archive::new(reader);
    let mut entries = Vec::new();

    for entry in archive.entries().map_err(|err| ArchiveError::corrupt(err.to_string()))? {
        limits.check_entry_count(entries.len())?;

        let mut entry = entry.map_err(|err| ArchiveError::corrupt(err.to_string()))?;
        let header = entry.header();

        if header.entry_type().is_symlink() {
            continue;
        }

        let raw_path = entry
            .path()
            .map_err(|err| ArchiveError::corrupt(err.to_string()))?
            .display()
            .to_string();
        let path = match sanitize_archive_path(&raw_path) {
            Ok(path) => path,
            Err(_) => continue,
        };

        if header.entry_type().is_dir() {
            entries.push(ExtractedEntry::directory(path));
            continue;
        }

        let declared_size = header.size().unwrap_or(0);
        limits.check_entry_size(declared_size)?;

        let mut data = Vec::with_capacity(declared_size.min(limits.max_entry_bytes) as usize);
        entry
            .read_to_end(&mut data)
            .map_err(|err| ArchiveError::corrupt(err.to_string()))?;
        limits.check_entry_size(data.len() as u64)?;

        entries.push(ExtractedEntry::file(path, data, None));
    }

    Ok(entries)
}
