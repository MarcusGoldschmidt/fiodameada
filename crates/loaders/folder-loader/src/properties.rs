use std::fs::{FileType, Metadata};
use std::path::Path;
use std::time::SystemTime;

use chrono::{DateTime, Utc};

pub fn build_properties(path: &Path, metadata: &Metadata, file_type: &FileType) -> serde_json::Value {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();

    let kind = if file_type.is_dir() { "directory" } else { "file" };

    let mut props = serde_json::Map::new();
    props.insert("kind".into(), serde_json::Value::String(kind.into()));
    props.insert("name".into(), serde_json::Value::String(name.clone()));
    props.insert("os_size".into(), serde_json::Value::Number(metadata.len().into()));
    props.insert(
        "is_symlink".into(),
        serde_json::Value::Bool(file_type.is_symlink()),
    );
    props.insert(
        "is_readonly".into(),
        serde_json::Value::Bool(metadata.permissions().readonly()),
    );
    props.insert(
        "is_hidden".into(),
        serde_json::Value::Bool(name.starts_with('.')),
    );

    if let Some(ext) = path.extension().and_then(|e| e.to_str()).filter(|e| !e.is_empty()) {
        props.insert("extension".into(), serde_json::Value::String(ext.into()));
    }

    if let Ok(time) = metadata.modified() {
        if let Some(ts) = system_time_to_rfc3339(time) {
            props.insert("modified_at".into(), serde_json::Value::String(ts));
        }
    }

    if let Ok(time) = metadata.accessed() {
        if let Some(ts) = system_time_to_rfc3339(time) {
            props.insert("accessed_at".into(), serde_json::Value::String(ts));
        }
    }

    if let Ok(time) = metadata.created() {
        if let Some(ts) = system_time_to_rfc3339(time) {
            props.insert("created_at".into(), serde_json::Value::String(ts));
        }
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};

        props.insert(
            "mode".into(),
            serde_json::Value::Number(metadata.permissions().mode().into()),
        );
        props.insert("dev".into(), serde_json::Value::Number(metadata.dev().into()));
        props.insert("ino".into(), serde_json::Value::Number(metadata.ino().into()));
        props.insert(
            "nlink".into(),
            serde_json::Value::Number(metadata.nlink().into()),
        );
        props.insert("uid".into(), serde_json::Value::Number(metadata.uid().into()));
        props.insert("gid".into(), serde_json::Value::Number(metadata.gid().into()));
    }

    serde_json::Value::Object(props)
}

fn system_time_to_rfc3339(time: SystemTime) -> Option<String> {
    Some(DateTime::<Utc>::from(time).to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
}
