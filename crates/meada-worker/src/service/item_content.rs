use meada_core::{ContentHash, ContentHashDigest};
use meada_extractor::DerivedEvidenceContent;
use meada_loader::{Item, ItemContent};
use meada_storage::StorageService;
use tempfile::NamedTempFile;
use tokio::fs::File;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};

const SNIFF_PREFIX_LEN: usize = 512;
const READ_BUF_LEN: usize = 64 * 1024;

pub struct ItemContentDigest {
    pub hash: ContentHash,
    pub sniff_prefix: Vec<u8>,
}

#[derive(Debug)]
pub enum StagedContent<'a> {
    Inline { data: &'a bytes::Bytes },
    StoredTemp { path: &'a str },
}

impl<'a> From<&'a ItemContent> for StagedContent<'a> {
    fn from(content: &'a ItemContent) -> Self {
        match content {
            ItemContent::Inline { data } => StagedContent::Inline { data },
            ItemContent::StoredTemp { path } => StagedContent::StoredTemp { path },
            ItemContent::Referenced { .. } => unreachable!("referenced content uses digest_referenced_path"),
        }
    }
}

impl<'a> From<&'a DerivedEvidenceContent> for StagedContent<'a> {
    fn from(content: &'a DerivedEvidenceContent) -> Self {
        match content {
            DerivedEvidenceContent::Inline { data } => StagedContent::Inline { data },
            DerivedEvidenceContent::StoredTemp { path } => StagedContent::StoredTemp { path },
        }
    }
}

#[tracing::instrument]
pub async fn digest_referenced_path(path: &str) -> anyhow::Result<ItemContentDigest> {
    let mut source = File::open(path).await?;
    Ok(read_digest(&mut source).await?)
}

#[tracing::instrument(skip(item, storage), fields(source_key = %item.source_key, size = item.size))]
pub async fn ingest_item_content(
    item: &Item,
    storage: &dyn StorageService,
) -> anyhow::Result<ItemContentDigest> {
    match &item.content {
        ItemContent::Referenced { path } => digest_referenced_path(path).await,
        content => ingest_staged_content(content.into(), storage).await,
    }
}

#[tracing::instrument(skip(derived, storage), fields(source_key = %derived.source_key, size = derived.size))]
pub async fn ingest_derived_evidence_content(
    derived: &meada_extractor::DerivedEvidence,
    storage: &dyn StorageService,
) -> anyhow::Result<ItemContentDigest> {
    ingest_staged_content((&derived.content).into(), storage).await
}

#[tracing::instrument(skip(content, storage))]
pub async fn ingest_staged_content(
    content: StagedContent<'_>,
    storage: &dyn StorageService,
) -> anyhow::Result<ItemContentDigest> {
    match content {
        StagedContent::Inline { data } => ingest_inline(data, storage).await,
        StagedContent::StoredTemp { path } => ingest_stored_temp(path, storage).await,
    }
}

#[tracing::instrument(level = "debug", skip(storage))]
async fn ingest_inline(
    data: &bytes::Bytes,
    storage: &dyn StorageService,
) -> anyhow::Result<ItemContentDigest> {
    let sniff_len = data.len().min(SNIFF_PREFIX_LEN);
    let digest = ItemContentDigest {
        hash: ContentHash::from_bytes(data),
        sniff_prefix: data[..sniff_len].to_vec(),
    };

    let storage_key = format!("blobs/{}", digest.hash.sha256);
    if !storage.exists(&storage_key).await? {
        storage.store(&storage_key, data).await?;
    }

    Ok(digest)
}

#[tracing::instrument(level = "debug", skip(storage))]
async fn ingest_stored_temp(
    path: &str,
    storage: &dyn StorageService,
) -> anyhow::Result<ItemContentDigest> {
    let mut source = File::open(path).await?;
    let spool = NamedTempFile::new()?;
    let mut spool_writer = File::create(spool.path()).await?;

    let digest = read_digest_and_spool(&mut source, &mut spool_writer).await?;
    spool_writer.shutdown().await?;

    let storage_key = format!("blobs/{}", digest.hash.sha256);
    if !storage.exists(&storage_key).await? {
        let mut spool_reader = File::open(spool.path()).await?;
        storage
            .store_reader(&storage_key, &mut spool_reader)
            .await?;
    }

    Ok(digest)
}

#[tracing::instrument(level = "debug", skip(reader))]
async fn read_digest(reader: &mut (impl AsyncRead + Unpin)) -> anyhow::Result<ItemContentDigest> {
    let mut digest = ContentHashDigest::new();
    let mut sniff_prefix = Vec::with_capacity(SNIFF_PREFIX_LEN);
    let mut buf = [0u8; READ_BUF_LEN];

    loop {
        let n = reader.read(&mut buf).await?;
        if n == 0 {
            break;
        }

        let chunk = &buf[..n];
        digest.update(chunk);
        if sniff_prefix.len() < SNIFF_PREFIX_LEN {
            let remaining = SNIFF_PREFIX_LEN - sniff_prefix.len();
            sniff_prefix.extend_from_slice(&chunk[..chunk.len().min(remaining)]);
        }
    }

    Ok(ItemContentDigest {
        hash: digest.finish(),
        sniff_prefix,
    })
}

#[tracing::instrument(level = "debug", skip(reader, spool_writer))]
async fn read_digest_and_spool(
    reader: &mut (impl AsyncRead + Unpin),
    spool_writer: &mut (impl AsyncWriteExt + Unpin),
) -> anyhow::Result<ItemContentDigest> {
    let mut digest = ContentHashDigest::new();
    let mut sniff_prefix = Vec::with_capacity(SNIFF_PREFIX_LEN);
    let mut buf = [0u8; READ_BUF_LEN];

    loop {
        let n = reader.read(&mut buf).await?;
        if n == 0 {
            break;
        }

        let chunk = &buf[..n];
        digest.update(chunk);
        if sniff_prefix.len() < SNIFF_PREFIX_LEN {
            let remaining = SNIFF_PREFIX_LEN - sniff_prefix.len();
            sniff_prefix.extend_from_slice(&chunk[..chunk.len().min(remaining)]);
        }
        spool_writer.write_all(chunk).await?;
    }

    Ok(ItemContentDigest {
        hash: digest.finish(),
        sniff_prefix,
    })
}
