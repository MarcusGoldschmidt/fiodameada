use anyhow::{Context, bail};
use meada::DB;
use meada_storage::StorageService;
use meada_worker::parse_record_id;
use tracing::Instrument;

pub struct EvidenceContentMeta {
    pub content_type: String,
    pub filename: String,
    pub reader: Box<dyn tokio::io::AsyncRead + Send + Unpin>,
}

pub async fn open_evidence_content(
    db: &DB,
    storage: &dyn StorageService,
    id: &str,
) -> anyhow::Result<EvidenceContentMeta> {
    let span = tracing::info_span!("open_evidence_content", evidence_id = %id);
    async {
    let evidence_id = parse_record_id(id)?;
    let evidence = meada::db::evidences::get_evidence(db, &evidence_id)
        .await
        .context("failed to fetch evidence")?
        .context("evidence not found")?;

    let reader = if let Some(key) = evidence.storage_key.as_deref() {
        storage
            .get_reader(key)
            .await
            .context("failed to read blob")?
    } else if let Some(path) = evidence.local_path.as_deref() {
        let file = tokio::fs::File::open(path)
            .await
            .with_context(|| format!("failed to open {path}"))?;
        Box::new(file)
    } else {
        bail!("evidence has no accessible content");
    };

    let content_type = evidence
        .mime_type
        .as_deref()
        .or(evidence.storage_content_type.as_deref())
        .unwrap_or("application/octet-stream")
        .to_string();

    let filename = evidence
        .source_key
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(&evidence.source_key)
        .to_string();

    Ok(EvidenceContentMeta {
        content_type,
        filename,
        reader,
    })
    }
    .instrument(span)
    .await
}

pub fn content_disposition(filename: &str, download: bool) -> String {
    let disposition = if download { "attachment" } else { "inline" };
    let safe = filename.replace('"', "");
    format!("{disposition}; filename=\"{safe}\"")
}
