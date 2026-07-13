use std::io::{Cursor, Read};

use zip::read::ZipArchive;
use zip::result::ZipError;

use crate::entry::ExtractedEntry;
use crate::error::ArchiveError;
use crate::limits::Limits;
use crate::path::sanitize_archive_path;

pub fn extract_zip(bytes: &[u8], limits: &Limits) -> Result<Vec<ExtractedEntry>, ArchiveError> {
    let cursor = Cursor::new(bytes);
    let mut archive = ZipArchive::new(cursor).map_err(map_zip_error)?;

    let mut entries = Vec::new();
    for index in 0..archive.len() {
        limits.check_entry_count(entries.len())?;

        let mut file = archive.by_index(index).map_err(map_zip_error)?;
        let raw_path = file.name().to_string();

        if file.is_symlink() {
            continue;
        }

        let path = match sanitize_archive_path(&raw_path) {
            Ok(path) => path,
            Err(_) => continue,
        };

        if file.is_dir() {
            entries.push(ExtractedEntry::directory(path));
            continue;
        }

        if file.encrypted() {
            return Err(ArchiveError::Encrypted);
        }

        let compressed_size = Some(file.compressed_size());
        let declared_size = file.size();
        limits.check_entry_size(declared_size)?;

        let mut data = Vec::with_capacity(declared_size.min(limits.max_entry_bytes) as usize);
        file.read_to_end(&mut data)
            .map_err(|err| ArchiveError::corrupt(err.to_string()))?;
        limits.check_entry_size(data.len() as u64)?;

        entries.push(ExtractedEntry::file(path, data, compressed_size));
    }

    Ok(entries)
}

fn map_zip_error(err: ZipError) -> ArchiveError {
    match err {
        ZipError::UnsupportedArchive(feature) => {
            let message = format!("{feature:?}");
            if message.to_ascii_lowercase().contains("encrypt") {
                ArchiveError::Encrypted
            } else {
                ArchiveError::corrupt(message)
            }
        }
        other => ArchiveError::corrupt(other.to_string()),
    }
}
