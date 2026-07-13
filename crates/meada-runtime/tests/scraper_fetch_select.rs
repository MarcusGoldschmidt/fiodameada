use meada_runtime::{RuntimeBuilder, RuntimeError};
use wiremock::matchers::{body_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn scraper_fetch_and_select_with_wiremock() -> Result<(), RuntimeError> {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/page"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/html")
                .set_body_string(
                    r#"<!doctype html><html><body><h1 id="title">Hello</h1><a class="item" href="/next">Next</a></body></html>"#,
                ),
        )
        .mount(&server)
        .await;

    let mut runtime = RuntimeBuilder::new().build()?;
    let url = format!("{}/page", server.uri());
    let script = format!(
        r#"
const doc = await meada.scraper.get("{url}");
if (doc.status !== 200) throw new Error(`status=${{doc.status}}`);
const title = doc.selectOne("h1");
if (!title || title.text() !== "Hello") throw new Error("missing title");
const links = doc.select("a.item");
if (links.length !== 1 || links[0].attr("href") !== "/next") throw new Error("missing link");
console.log("scraper ok");
"#
    );

    runtime.execute_script_async("<test>", script).await?;
    Ok(())
}

#[tokio::test]
async fn scraper_post_json_with_wiremock() -> Result<(), RuntimeError> {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/items"))
        .and(body_json(serde_json::json!({ "query": "emendas" })))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "application/json")
                .set_body_json(serde_json::json!({
                    "items": [{ "id": "abc", "title": "Item 1" }]
                })),
        )
        .mount(&server)
        .await;

    let mut runtime = RuntimeBuilder::new().build()?;
    let url = format!("{}/api/items", server.uri());
    let script = format!(
        r#"
const res = await meada.scraper.post("{url}", {{
  json: {{ query: "emendas" }},
}});
if (res.status !== 200) throw new Error(`status=${{res.status}}`);
const data = res.json();
if (data.items.length !== 1 || data.items[0].id !== "abc") throw new Error("invalid json");
console.log("json ok");
"#
    );

    runtime.execute_script_async("<test>", script).await?;
    Ok(())
}
