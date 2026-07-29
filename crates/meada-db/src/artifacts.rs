use crate::DB;
use crate::query::{take_one, take_option, take_vec};
use anyhow::Context;
use meada_core::{Artifact, ArtifactValueField, CreateArtifactInput, build_artifact_search_text};
use surrealdb::types::{RecordId, object};
use uuid::Uuid;

#[tracing::instrument(skip(db, input))]
pub async fn create_artifact(db: &DB, input: CreateArtifactInput) -> anyhow::Result<Artifact> {
    let evidence = crate::evidences::get_evidence(db, &input.evidence_id)
        .await?
        .context("evidence not found")?;
    if evidence.case_id != input.case_id {
        anyhow::bail!("evidence does not belong to case");
    }

    let id = RecordId::new("artifact", Uuid::new_v4().to_string());
    let artifact_key = input.artifact_key();
    let search_text = build_artifact_search_text(
        input.artifact_group.as_str(),
        &artifact_key,
        &input.properties,
        &input.value,
    );

    let mut response = db
        .query(
            "CREATE $id SET
                case_id = $case_id,
                evidence_id = $evidence_id,
                root_evidence_id = $root_evidence_id,
                artifact_group = $artifact_group,
                artifact_key = $artifact_key,
                value = $value,
                properties = $properties,
                search_text = $search_text,
                created_at = time::now()",
        )
        .bind(object! {
            id: id.clone(),
            case_id: input.case_id,
            evidence_id: input.evidence_id,
            root_evidence_id: evidence.root_evidence_id,
            artifact_group: input.artifact_group.0.clone(),
            artifact_key: artifact_key,
            value: ArtifactValueField::from(input.value),
            properties: input.properties,
            search_text: search_text,
        })
        .await
        .context("failed to create artifact")?;

    take_one(&mut response, "artifact creation returned no record")
}

#[tracing::instrument(skip(db))]
pub async fn get_artifact(db: &DB, id: &RecordId) -> anyhow::Result<Option<Artifact>> {
    let mut response = db
        .query("SELECT * FROM $id")
        .bind(object! { id: id.clone() })
        .await
        .context("failed to fetch artifact")?;

    take_option(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn list_artifacts_by_evidence(
    db: &DB,
    evidence_id: &RecordId,
) -> anyhow::Result<Vec<Artifact>> {
    let mut response = db
        .query("SELECT * FROM artifact WHERE evidence_id = $evidence_id")
        .bind(object! { evidence_id: evidence_id.clone() })
        .await
        .context("failed to list artifacts")?;

    take_vec(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn list_artifacts_by_case(db: &DB, case_id: &RecordId) -> anyhow::Result<Vec<Artifact>> {
    let mut response = db
        .query("SELECT * FROM artifact WHERE case_id = $case_id")
        .bind(object! { case_id: case_id.clone() })
        .await
        .context("failed to list artifacts by case")?;

    take_vec(&mut response)
}

#[tracing::instrument(skip(db))]
pub async fn list_artifacts_by_root_evidence(
    db: &DB,
    root_id: &RecordId,
) -> anyhow::Result<Vec<Artifact>> {
    let mut response = db
        .query(
            "SELECT * FROM artifact
             WHERE root_evidence_id = $root_id OR evidence_id = $root_id",
        )
        .bind(object! { root_id: root_id.clone() })
        .await
        .context("failed to list artifacts by root evidence")?;

    take_vec(&mut response)
}
