use crate::entry::ExtractedEntry;
use crate::error::ArchiveError;
use crate::format::Format;
use crate::gzip::extract_gzip;
use crate::limits::Limits;
use crate::rar::extract_rar;
use crate::sevenz::extract_sevenz;
use crate::tar::extract_tar_variant;
use crate::zip::extract_zip;

pub fn extract_archive(
    bytes: &[u8],
    format: Format,
    source_key: &str,
    limits: &Limits,
) -> Result<Vec<ExtractedEntry>, ArchiveError> {
    match format {
        Format::Zip => extract_zip(bytes, limits),
        Format::Tar | Format::TarGz | Format::TarBz2 | Format::TarXz => {
            extract_tar_variant(bytes, format, limits)
        }
        Format::Gzip => extract_gzip(bytes, source_key, limits),
        Format::SevenZ => extract_sevenz(bytes, limits),
        Format::Rar => extract_rar(bytes, limits),
    }
}
