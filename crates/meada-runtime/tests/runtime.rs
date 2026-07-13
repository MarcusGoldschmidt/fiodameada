use std::path::PathBuf;

use deno_core::OpState;
use meada_runtime::{RuntimeBuilder, RuntimeError, extension, op2};

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

#[tokio::test]
async fn executes_typescript_hello_fixture() -> Result<(), RuntimeError> {
    let mut runtime = RuntimeBuilder::new().build()?;
    runtime
        .execute_file(fixtures_dir().join("hello.ts"))
        .await?;
    Ok(())
}

#[tokio::test]
async fn executes_typescript_ops_fixture() -> Result<(), RuntimeError> {
    let mut runtime = RuntimeBuilder::new().build()?;
    runtime.execute_file(fixtures_dir().join("ops.ts")).await?;
    Ok(())
}

#[derive(Clone)]
struct TestService {
    value: String,
}

#[op2]
#[string]
fn op_greet(#[string] name: String) -> String {
    format!("Hello, {name}!")
}

#[op2]
#[string]
fn op_service_value(state: &mut OpState) -> String {
    let service = state.borrow::<TestService>();
    service.value.clone()
}

extension!(
    greet_ext,
    ops = [op_greet, op_service_value],
);

#[tokio::test]
async fn custom_extension_and_op_state() -> Result<(), RuntimeError> {
    let mut runtime = RuntimeBuilder::new()
        .extension(greet_ext::init())
        .op_state(|state| {
            state.put(TestService {
                value: "configured-at-startup".to_string(),
            });
        })
        .build()?;

    let script = r#"
const greeting = Deno.core.ops.op_greet("meada");
const serviceValue = Deno.core.ops.op_service_value();
if (greeting !== "Hello, meada!") {
  throw new Error(`unexpected greeting: ${greeting}`);
}
if (serviceValue !== "configured-at-startup") {
  throw new Error(`unexpected service value: ${serviceValue}`);
}
console.log("custom extension ok");
"#;

    runtime.execute_script("<test>", script)?;
    Ok(())
}
