use serde::{Deserialize, Serialize};
use surrealdb::types::SurrealValue;

#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[surreal(untagged)]
pub enum ProcessingStatus {
    Discovered,
    Stored,
    Queued,
    Processing,
    Completed,
    Failed,
    Skipped,
}

#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct TextSpan {
    pub start: u32,
    pub end: u32,
    pub text: String,
}

#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct StorageRef {
    pub key: String,
    pub size: u64,
    pub content_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentHash {
    pub md5: String,
    pub sha1: String,
    pub sha256: String,
}

pub struct ContentHashDigest {
    md5: md5::Md5,
    sha1: sha1::Sha1,
    sha256: sha2::Sha256,
}

impl ContentHashDigest {
    pub fn new() -> Self {
        use md5::Digest as Md5Digest;
        use sha1::Digest as Sha1Digest;
        use sha2::Digest as Sha2Digest;

        Self {
            md5: Md5Digest::new(),
            sha1: Sha1Digest::new(),
            sha256: Sha2Digest::new(),
        }
    }

    pub fn update(&mut self, chunk: &[u8]) {
        use md5::Digest as Md5Digest;
        use sha1::Digest as Sha1Digest;
        use sha2::Digest as Sha2Digest;

        Md5Digest::update(&mut self.md5, chunk);
        Sha1Digest::update(&mut self.sha1, chunk);
        Sha2Digest::update(&mut self.sha256, chunk);
    }

    pub fn finish(self) -> ContentHash {
        use md5::Digest as Md5Digest;
        use sha1::Digest as Sha1Digest;
        use sha2::Digest as Sha2Digest;

        ContentHash {
            md5: format!("{:x}", Md5Digest::finalize(self.md5)),
            sha1: format!("{:x}", Sha1Digest::finalize(self.sha1)),
            sha256: format!("{:x}", Sha2Digest::finalize(self.sha256)),
        }
    }
}

impl Default for ContentHashDigest {
    fn default() -> Self {
        Self::new()
    }
}

impl ContentHash {
    pub fn from_bytes(data: &[u8]) -> Self {
        let mut digest = ContentHashDigest::new();
        digest.update(data);
        digest.finish()
    }

    pub fn from_read<R: std::io::Read>(mut reader: R) -> std::io::Result<Self> {
        let mut digest = ContentHashDigest::new();
        let mut buf = [0u8; 64 * 1024];

        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            digest.update(&buf[..n]);
        }

        Ok(digest.finish())
    }
}

#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct LoaderPaginationMetrics {
    pub bytes_collected: u64,
    pub run_count: u64,
    pub duration_ms: u64,
}

impl Default for LoaderPaginationMetrics {
    fn default() -> Self {
        Self {
            bytes_collected: 0,
            run_count: 0,
            duration_ms: 0,
        }
    }
}
