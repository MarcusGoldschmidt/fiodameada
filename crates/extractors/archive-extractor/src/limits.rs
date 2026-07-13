/// Máximo de entradas extraídas por invocação do extractor.
pub const MAX_ENTRIES: usize = 10_000;

/// Tamanho máximo descomprimido por entrada (512 MiB).
pub const MAX_ENTRY_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_entries: usize,
    pub max_entry_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_entries: MAX_ENTRIES,
            max_entry_bytes: MAX_ENTRY_BYTES,
        }
    }
}

impl Limits {
    pub fn check_entry_size(&self, size: u64) -> Result<(), crate::error::ArchiveError> {
        if size > self.max_entry_bytes {
            return Err(crate::error::ArchiveError::SizeLimit {
                size,
                limit: self.max_entry_bytes,
            });
        }
        Ok(())
    }

    pub fn check_entry_count(&self, count: usize) -> Result<(), crate::error::ArchiveError> {
        if count >= self.max_entries {
            return Err(crate::error::ArchiveError::EntryLimit {
                count: count as u64,
                limit: self.max_entries as u64,
            });
        }
        Ok(())
    }
}
