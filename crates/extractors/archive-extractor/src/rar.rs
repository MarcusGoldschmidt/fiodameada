use std::io::Write;
use std::sync::{Arc, Mutex};

use rars::{ArchiveReader, Error as RarError};

use crate::entry::ExtractedEntry;
use crate::error::ArchiveError;
use crate::limits::Limits;
use crate::path::sanitize_archive_path;

pub fn extract_rar(bytes: &[u8], limits: &Limits) -> Result<Vec<ExtractedEntry>, ArchiveError> {
    let archive = ArchiveReader::read(bytes).map_err(map_rar_error)?;

    for member in archive.members() {
        if member.meta.is_encrypted {
            return Err(ArchiveError::Encrypted);
        }
        if member.meta.is_split_before || member.meta.is_split_after {
            return Err(ArchiveError::skip("multi-volume rar not supported"));
        }
    }

    let slots: Arc<Mutex<Vec<(String, bool, Vec<u8>)>>> = Arc::new(Mutex::new(Vec::new()));
    let limits = *limits;

    archive
        .extract_to(None, {
            let slots = slots.clone();
            move |meta| {
                limits
                    .check_entry_count(slots.lock().unwrap().len())
                    .map_err(|err| rar_error_from_archive(err))?;

                let raw_path = meta.name_lossy();
                let path = sanitize_archive_path(&raw_path).map_err(rar_error_from_archive)?;

                let mut guard = slots.lock().unwrap();
                let index = guard.len();
                guard.push((path, meta.is_directory, Vec::new()));
                drop(guard);

                Ok(Box::new(BufferedWriter {
                    slots: slots.clone(),
                    index,
                }) as Box<dyn Write>)
            }
        })
        .map_err(map_rar_error)?;

    let mut collected = Vec::new();
    for (path, is_directory, data) in slots.lock().unwrap().drain(..) {
        if is_directory {
            collected.push(ExtractedEntry::directory(path));
            continue;
        }
        limits.check_entry_size(data.len() as u64)?;
        collected.push(ExtractedEntry::file(path, data, None));
    }

    Ok(collected)
}

struct BufferedWriter {
    slots: Arc<Mutex<Vec<(String, bool, Vec<u8>)>>>,
    index: usize,
}

impl Write for BufferedWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.slots.lock().unwrap()[self.index].2.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.slots.lock().unwrap()[self.index].2.flush()
    }
}

fn rar_error_from_archive(err: ArchiveError) -> RarError {
    match err {
        ArchiveError::EntryLimit { count, limit } => RarError::Rar50BufferedDecodeLimitExceeded {
            limit,
            required: count,
        },
        ArchiveError::SizeLimit { size, limit } => RarError::Rar50BufferedDecodeLimitExceeded {
            limit,
            required: size,
        },
        ArchiveError::PathTraversal(_) => RarError::InvalidHeader("unsafe archive path"),
        _ => RarError::InvalidHeader("archive extraction failed"),
    }
}

fn map_rar_error(err: RarError) -> ArchiveError {
    match err {
        RarError::NeedPassword | RarError::WrongPasswordOrCorruptData => ArchiveError::Encrypted,
        RarError::UnsupportedEncryption { .. } => ArchiveError::Encrypted,
        RarError::Rar50BufferedDecodeLimitExceeded { limit, required } => {
            if required > limit {
                ArchiveError::SizeLimit {
                    size: required,
                    limit,
                }
            } else {
                ArchiveError::EntryLimit {
                    count: required,
                    limit,
                }
            }
        }
        other => {
            let message = other.to_string();
            let lower = message.to_ascii_lowercase();
            if lower.contains("password") || lower.contains("encrypt") {
                ArchiveError::Encrypted
            } else if lower.contains("volume") || lower.contains("split") {
                ArchiveError::skip("multi-volume rar not supported")
            } else {
                ArchiveError::corrupt(message)
            }
        }
    }
}
