#[derive(Debug, Clone)]
pub struct ExtractedEntry {
    pub path: String,
    pub is_directory: bool,
    pub compressed_size: Option<u64>,
    pub uncompressed_size: u64,
    pub data: Vec<u8>,
}

impl ExtractedEntry {
    pub fn directory(path: String) -> Self {
        Self {
            path,
            is_directory: true,
            compressed_size: None,
            uncompressed_size: 0,
            data: Vec::new(),
        }
    }

    pub fn file(
        path: String,
        data: Vec<u8>,
        compressed_size: Option<u64>,
    ) -> Self {
        let uncompressed_size = data.len() as u64;
        Self {
            path,
            is_directory: false,
            compressed_size,
            uncompressed_size,
            data,
        }
    }
}
