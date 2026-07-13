use std::io::Read;
use std::path::Path;

use crate::entry::ExtractedEntry;
use crate::error::ArchiveError;
use crate::limits::Limits;
use crate::path::sanitize_archive_path;

pub fn extract_gzip(
    bytes: &[u8],
    source_key: &str,
    limits: &Limits,
) -> Result<Vec<ExtractedEntry>, ArchiveError> {
    let mut decoder = flate2::read::GzDecoder::new(bytes);
    let mut data = Vec::new();
    decoder
        .read_to_end(&mut data)
        .map_err(|err| ArchiveError::corrupt(err.to_string()))?;
    limits.check_entry_size(data.len() as u64)?;

    let path = output_name_from_source_key(source_key);
    let path = sanitize_archive_path(&path)?;

    Ok(vec![ExtractedEntry::file(path, data, Some(bytes.len() as u64))])
}

fn output_name_from_source_key(source_key: &str) -> String {
    let file_name = source_key.rsplit('/').next().unwrap_or(source_key);
    Path::new(file_name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("decompressed")
        .to_string()
}
