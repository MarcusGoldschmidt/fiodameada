use anyhow::Context;
use meada::core::{Case, CreateCaseInput, CreateSourceInput, Source, SourceConfig};
use meada::DB;

pub async fn get_or_create_case(db: &DB, input: CreateCaseInput) -> anyhow::Result<Case> {
    if let Some(case) = meada::db::cases::get_case_by_name(db, input.name.clone())
        .await
        .context("failed to look up case")?
    {
        return Ok(case);
    }

    meada::db::cases::create_case(db, input)
        .await
        .context("failed to create case")
}

pub async fn get_or_create_source_by_name(
    db: &DB,
    input: CreateSourceInput,
) -> anyhow::Result<Source> {
    let existing = meada::db::sources::list_sources_by_case(db, &input.case_id)
        .await
        .context("failed to list sources")?
        .into_iter()
        .find(|s| s.name == input.name);

    if let Some(source) = existing {
        return Ok(source);
    }

    meada::db::sources::create_source(db, input)
        .await
        .context("failed to create source")
}

pub async fn get_or_create_folder_source(
    db: &DB,
    case_id: surrealdb::types::RecordId,
    folder_path: &str,
    source_name: String,
    copy_blobs: bool,
) -> anyhow::Result<Source> {
    let existing = meada::db::sources::list_sources_by_case(db, &case_id)
        .await
        .context("failed to list sources")?
        .into_iter()
        .find(|s| match &s.config {
            SourceConfig::Folder { path, .. } => path == folder_path,
            SourceConfig::Runtime { .. } => false,
        });

    if let Some(source) = existing {
        return Ok(source);
    }

    meada::db::sources::create_source(
        db,
        CreateSourceInput {
            case_id,
            name: source_name,
            config: SourceConfig::Folder {
                path: folder_path.to_string(),
                copy_blobs,
            },
            enabled: true,
            schedule: None,
        },
    )
    .await
    .context("failed to create source")
}

#[cfg(test)]
mod tests {
    use super::*;
    use meada::DbConfig;
    use meada_core::CreateCaseInput;

    async fn memory_db() -> DB {
        meada::db::connect(&DbConfig::memory())
            .await
            .expect("connect")
    }

    #[tokio::test]
    async fn reuses_existing_case_by_name() {
        let db = memory_db().await;
        let created = meada::db::cases::create_case(
            &db,
            CreateCaseInput {
                name: "existing".into(),
                description: Some("desc".into()),
                metadata: serde_json::json!({}),
            },
        )
        .await
        .unwrap();

        let found = get_or_create_case(
            &db,
            CreateCaseInput {
                name: "existing".into(),
                description: None,
                metadata: serde_json::json!({}),
            },
        )
        .await
        .unwrap();

        assert_eq!(found.id, created.id);
    }

    #[tokio::test]
    async fn creates_case_when_missing() {
        let db = memory_db().await;
        let case = get_or_create_case(
            &db,
            CreateCaseInput {
                name: "new-case".into(),
                description: None,
                metadata: serde_json::json!({}),
            },
        )
        .await
        .unwrap();

        assert_eq!(case.name, "new-case");
    }

    #[tokio::test]
    async fn reuses_existing_source_by_name() {
        let db = memory_db().await;
        let case = get_or_create_case(
            &db,
            CreateCaseInput {
                name: "case".into(),
                description: None,
                metadata: serde_json::json!({}),
            },
        )
        .await
        .unwrap();

        let created = meada::db::sources::create_source(
            &db,
            CreateSourceInput {
                case_id: case.id.clone(),
                name: "src-a".into(),
                config: SourceConfig::folder("/tmp/a"),
                enabled: true,
                schedule: None,
            },
        )
        .await
        .unwrap();

        let found = get_or_create_source_by_name(
            &db,
            CreateSourceInput {
                case_id: case.id,
                name: "src-a".into(),
                config: SourceConfig::folder("/tmp/b"),
                enabled: false,
                schedule: None,
            },
        )
        .await
        .unwrap();

        assert_eq!(found.id, created.id);
        assert!(matches!(found.config, SourceConfig::Folder { path, .. } if path == "/tmp/a"));
    }

    #[tokio::test]
    async fn creates_source_by_name_when_missing() {
        let db = memory_db().await;
        let case = get_or_create_case(
            &db,
            CreateCaseInput {
                name: "case".into(),
                description: None,
                metadata: serde_json::json!({}),
            },
        )
        .await
        .unwrap();

        let source = get_or_create_source_by_name(
            &db,
            CreateSourceInput {
                case_id: case.id,
                name: "new-src".into(),
                config: SourceConfig::folder("/tmp/new"),
                enabled: true,
                schedule: None,
            },
        )
        .await
        .unwrap();

        assert_eq!(source.name, "new-src");
    }
}
