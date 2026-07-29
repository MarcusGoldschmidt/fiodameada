use chrono::{DateTime, Utc};
use surrealdb::types::{RecordId, SurrealValue};

use crate::models::common::{ContentHash, ProcessingStatus, StorageRef};

#[derive(SurrealValue, Debug, Clone)]
pub struct Evidence {
    pub id: RecordId,
    pub case_id: RecordId,
    pub parent_evidence_id: Option<RecordId>,
    pub root_evidence_id: Option<RecordId>,
    pub source_id: RecordId,
    pub source_key: String,
    pub hash_md5: String,
    pub hash_sha1: String,
    pub hash_sha256: String,
    pub storage_key: Option<String>,
    pub storage_size: Option<u64>,
    pub storage_content_type: Option<String>,
    pub local_path: Option<String>,
    pub mime_type: Option<String>,
    pub size: u64,
    pub properties: serde_json::Value,
    pub search_text: Option<String>,
    pub status: ProcessingStatus,
    pub collected_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Evidence {
    pub fn hash(&self) -> ContentHash {
        ContentHash {
            md5: self.hash_md5.clone(),
            sha1: self.hash_sha1.clone(),
            sha256: self.hash_sha256.clone(),
        }
    }

    pub fn storage(&self) -> Option<StorageRef> {
        self.storage_key.as_ref().map(|key| StorageRef {
            key: key.clone(),
            size: self.storage_size.unwrap_or(self.size),
            content_type: self.storage_content_type.clone(),
        })
    }
}

#[derive(Debug, Clone)]
pub struct CreateEvidenceInput {
    pub case_id: RecordId,
    pub parent_evidence_id: Option<RecordId>,
    pub source_id: RecordId,
    pub source_key: String,
    pub hash: ContentHash,
    pub storage: Option<StorageRef>,
    pub local_path: Option<String>,
    pub mime_type: Option<String>,
    pub size: u64,
    pub properties: serde_json::Value,
    pub collected_at: DateTime<Utc>,
    pub body_text: Option<String>,
}
