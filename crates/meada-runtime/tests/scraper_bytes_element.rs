use meada_runtime::{RuntimeBuilder, RuntimeError};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn scraper_bytes_returns_binary_body() -> Result<(), RuntimeError> {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/doc.pdf"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "application/pdf")
                .set_body_bytes(b"%PDF-1.4"),
        )
        .mount(&server)
        .await;

    let mut runtime = RuntimeBuilder::new().build()?;
    let url = format!("{}/doc.pdf", server.uri());
    let script = format!(
        r#"
const res = await meada.scraper.get("{url}");
const bytes = res.bytes();
if (bytes.length !== 8) throw new Error(`len=${{bytes.length}}`);
if (bytes[0] !== 0x25 || bytes[1] !== 0x50) throw new Error("not pdf");
console.log("bytes ok");
"#
    );

    runtime.execute_script_async("<test>", script).await?;
    Ok(())
}

#[tokio::test]
async fn element_select_from_fragment() -> Result<(), RuntimeError> {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/table"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/html")
                .set_body_string(
                    r#"<html><body><table class="coresAlternadas"><tr><td>Ementa</td><td>2024</td></tr></table></body></html>"#,
                ),
        )
        .mount(&server)
        .await;

    let mut runtime = RuntimeBuilder::new().build()?;
    let url = format!("{}/table", server.uri());
    let script = format!(
        r#"
const doc = await meada.scraper.get("{url}");
const row = doc.selectOne(".coresAlternadas tr");
if (!row) throw new Error("missing row");
const cell = row.selectOne("td:nth-child(1)");
if (!cell || cell.text() !== "Ementa") throw new Error(`cell=${{cell?.text()}}`);
console.log("element select ok");
"#
    );

    runtime.execute_script_async("<test>", script).await?;
    Ok(())
}
