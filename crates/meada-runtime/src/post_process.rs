use std::path::Path;

use deno_core::resolve_path;

use crate::builder::RuntimeBuilder;
use crate::error::RuntimeError;

#[derive(Default)]
pub struct PostProcessState {
    pub result: Option<String>,
}

pub fn embedded_script_specifier(name: &str) -> String {
    format!("meada://regex/{name}")
}

pub async fn execute_normalize_script(
    script: impl AsRef<Path>,
    raw: &str,
) -> Result<Option<String>, RuntimeError> {
    let cwd = std::env::current_dir()?;
    let path = script.as_ref().to_string_lossy();
    let specifier = resolve_path(&path, &cwd)?;
    let specifier = specifier.to_string();
    let raw = raw.to_string();

    tokio::task::spawn_blocking(move || run_normalize_script_specifier(&specifier, &raw))
        .await
        .map_err(|err| anyhow::anyhow!("normalize task failed: {err}"))?
}

pub async fn execute_normalize_script_embedded(
    name: &str,
    source: &str,
    raw: &str,
) -> Result<Option<String>, RuntimeError> {
    let name = name.to_string();
    let source = source.to_string();
    let raw = raw.to_string();

    tokio::task::spawn_blocking(move || run_normalize_embedded(&name, &source, &raw))
        .await
        .map_err(|err| anyhow::anyhow!("normalize task failed: {err}"))?
}

fn run_normalize_script_specifier(
    specifier: &str,
    raw: &str,
) -> Result<Option<String>, RuntimeError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;

    runtime.block_on(execute_normalize_script_specifier(specifier, raw))
}

fn run_normalize_embedded(
    name: &str,
    source: &str,
    raw: &str,
) -> Result<Option<String>, RuntimeError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;

    runtime.block_on(execute_normalize_embedded(name, source, raw))
}

async fn execute_normalize_embedded(
    name: &str,
    source: &str,
    raw: &str,
) -> Result<Option<String>, RuntimeError> {
    let specifier = embedded_script_specifier(name);
    let mut runtime = RuntimeBuilder::new()
        .embedded_module(&specifier, source)
        .op_state(|state| {
            state.put(PostProcessState::default());
        })
        .build()?;

    execute_normalize_bootstrap(&mut runtime, &specifier, raw).await
}

async fn execute_normalize_script_specifier(
    specifier: &str,
    raw: &str,
) -> Result<Option<String>, RuntimeError> {
    let mut runtime = RuntimeBuilder::new()
        .op_state(|state| {
            state.put(PostProcessState::default());
        })
        .build()?;

    execute_normalize_bootstrap(&mut runtime, specifier, raw).await
}

async fn execute_normalize_bootstrap(
    runtime: &mut crate::runtime::MeadaRuntime,
    specifier: &str,
    raw: &str,
) -> Result<Option<String>, RuntimeError> {
    let raw_json = serde_json::to_string(raw).map_err(RuntimeError::from)?;

    let bootstrap = format!(
        r#"
const mod = await import("{specifier}");
const fn = mod.default?.normalize ?? mod.default;
if (typeof fn !== "function") {{
  throw new Error("normalize script must export a function");
}}
const value = fn({raw_json});
Deno.core.ops.op_post_process_result(value == null || value === undefined ? "" : String(value));
"#
    );

    runtime
        .execute_script_async("<post-process-bootstrap>", bootstrap)
        .await?;

    let state = runtime.js_runtime.op_state();
    let result = state
        .borrow()
        .borrow::<PostProcessState>()
        .result
        .clone();
    Ok(result.filter(|value| !value.is_empty()))
}
