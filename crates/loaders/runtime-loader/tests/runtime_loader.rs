use std::path::Path;

use meada_core::{Pagination, PaginationKind, SessionEventsConfig};
use meada_loader::LoaderError;
use runtime_loader::{execute_runtime_loader, load_runtime_params};
use tempfile::TempDir;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn runtime_loader_executes_typescript_loader() -> Result<(), LoaderError> {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/ficha"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "application/pdf")
                .set_body_bytes(b"%PDF-1.4"),
        )
        .mount(&server)
        .await;

    let dir = TempDir::new().unwrap();
    let params_path = dir.path().join("params.json");
    std::fs::write(
        &params_path,
        serde_json::json!({
            "chamber": "camara",
            "plp_ids": ["123"],
            "base_url": server.uri(),
        })
        .to_string(),
    )
    .unwrap();

    let loader_path = dir.path().join("loader.ts");
    std::fs::write(
        &loader_path,
        format!(
            r#"
const ROOT = "$$MEADA_ROOT_PAGINATION";

export default {{
  kind: () => "test",
  async load(session, pagination) {{
    if (pagination.key === ROOT) {{
      const params = await session.params();
      for (const id of params.plp_ids) {{
        await session.addChildPage("PLP", {{ type: "Cursor", cursor: id }});
      }}
      return;
    }}
    if (pagination.key === "PLP") {{
      const base = (await session.params()).base_url;
      const id = pagination.kind.cursor;
      await session.addItem({{
        id,
        item_group: "PLP",
        source_key: id,
        properties: {{ plpId: id, filesCount: 1 }},
      }}, "");
      await session.addPage({{
        key: "PLPFile",
        parent_id: id,
        kind: {{
          type: "CursorJson",
          json: JSON.stringify({{
            id,
            type: "Destaques",
            data: {{}},
            ementa: "Ementa",
            dataApresentacao: "2024-01-01",
            autor: "Autor",
            link: `${{base}}/ficha`,
          }}),
        }},
      }});
    }}
    if (pagination.key === "PLPFile") {{
      const file = JSON.parse(pagination.kind.json);
      const doc = await meada.scraper.get(file.link);
      await session.addItem({{
        id: file.id + "/file",
        item_group: "FILES",
        source_key: file.link,
        content_type: "application/pdf",
        properties: file,
      }}, doc.bytes());
    }}
  }},
}};
"#
        ),
    )
    .unwrap();

    let params = load_runtime_params(Some(&params_path), &serde_json::json!({}))
        .await
        .unwrap();

    let root = Pagination::new(
        "$$MEADA_ROOT_PAGINATION",
        PaginationKind::Cursor {
            cursor: String::new(),
        },
    );

    let events_config = SessionEventsConfig::default();

    let root_finish =
        execute_runtime_loader(root, 1024, events_config, &loader_path, &params).await?;
    assert_eq!(root_finish.result.pages.len(), 1);
    assert_eq!(root_finish.result.pages[0].key, "PLP");

    let plp = Pagination::new(
        "PLP",
        PaginationKind::Cursor {
            cursor: "123".to_string(),
        },
    );
    let plp_finish =
        execute_runtime_loader(plp, 1024, events_config, &loader_path, &params).await?;
    assert_eq!(plp_finish.result.items.len(), 1);
    assert_eq!(plp_finish.result.pages.len(), 1);

    let plp_file = plp_finish.result.pages[0].clone();
    let file_finish =
        execute_runtime_loader(plp_file, 1024, events_config, &loader_path, &params).await?;
    assert_eq!(file_finish.result.items.len(), 1);

    Ok(())
}

#[tokio::test]
async fn load_runtime_params_parses_json_file() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("params.json");
    std::fs::write(&path, r#"{"a":1}"#).unwrap();
    let value = load_runtime_params(Some(Path::new(&path)), &serde_json::json!({}))
        .await
        .unwrap();
    assert_eq!(value["a"], 1);
}
