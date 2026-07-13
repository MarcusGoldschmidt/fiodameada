use std::io::{Cursor, Read};
use std::path::PathBuf;

use sevenz_rust2::{decompress_with_extract_fn, ArchiveEntry, Error as SevenZError};

use crate::entry::ExtractedEntry;
use crate::error::ArchiveError;
use crate::limits::Limits;
use crate::path::sanitize_archive_path;

struct CollectContext {
    limits: Limits,
    collected: Vec<ExtractedEntry>,
    error: Option<ArchiveError>,
}

pub fn extract_sevenz(bytes: &[u8], limits: &Limits) -> Result<Vec<ExtractedEntry>, ArchiveError> {
    let cursor = Cursor::new(bytes);
    let mut context = CollectContext {
        limits: *limits,
        collected: Vec::new(),
        error: None,
    };
    let dest = PathBuf::from(".");

    let result = decompress_with_extract_fn(cursor, dest, |entry, reader, _dest_path| {
        if let Err(err) = process_entry(entry, reader, &mut context) {
            context.error = Some(err);
            return Err(SevenZError::Unsupported("archive limit exceeded".into()));
        }
        Ok(true)
    });

    if let Some(err) = context.error {
        return Err(err);
    }

    match result {
        Ok(()) => Ok(context.collected),
        Err(SevenZError::PasswordRequired) | Err(SevenZError::MaybeBadPassword(_)) => {
            Err(ArchiveError::Encrypted)
        }
        Err(err) => {
            let message = err.to_string();
            if message.to_ascii_lowercase().contains("password") {
                Err(ArchiveError::Encrypted)
            } else {
                Err(ArchiveError::corrupt(message))
            }
        }
    }
}

fn process_entry(
    entry: &ArchiveEntry,
    reader: &mut dyn Read,
    context: &mut CollectContext,
) -> Result<(), ArchiveError> {
    context.limits.check_entry_count(context.collected.len())?;

    let raw_path = entry.name();
    let path = match sanitize_archive_path(raw_path) {
        Ok(path) => path,
        Err(_) => return Ok(()),
    };

    if entry.is_directory() {
        context.collected.push(ExtractedEntry::directory(path));
        return Ok(());
    }

    if !entry.has_stream() {
        return Ok(());
    }

    let declared_size = entry.size;
    context.limits.check_entry_size(declared_size)?;

    let mut data = Vec::with_capacity(declared_size.min(context.limits.max_entry_bytes) as usize);
    reader
        .read_to_end(&mut data)
        .map_err(|err| ArchiveError::corrupt(err.to_string()))?;
    context.limits.check_entry_size(data.len() as u64)?;

    context.collected.push(ExtractedEntry::file(
        path,
        data,
        Some(entry.compressed_size),
    ));
    Ok(())
}
