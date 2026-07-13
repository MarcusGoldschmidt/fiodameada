use std::path::Path;

use deno_core::ModuleSpecifier;
use deno_core::PollEventLoopOptions;
use deno_core::resolve_path;

use crate::error::RuntimeError;

pub struct MeadaRuntime {
    pub(crate) js_runtime: deno_core::JsRuntime,
    pub(crate) _source_maps: std::rc::Rc<std::cell::RefCell<std::collections::HashMap<String, Vec<u8>>>>,
}

impl MeadaRuntime {
    pub async fn execute_file(&mut self, path: impl AsRef<Path>) -> Result<(), RuntimeError> {
        let cwd = std::env::current_dir()?;
        let path = path.as_ref().to_string_lossy();
        let specifier = resolve_path(&path, &cwd)?;
        self.execute_module(&specifier).await
    }

    pub async fn execute_module(
        &mut self,
        specifier: &ModuleSpecifier,
    ) -> Result<(), RuntimeError> {
        let mod_id = self.js_runtime.load_main_es_module(specifier).await?;
        let result = self.js_runtime.mod_evaluate(mod_id);
        self.js_runtime
            .run_event_loop(PollEventLoopOptions::default())
            .await?;
        result.await?;
        Ok(())
    }

    /// Import a loader module and invoke `export.default.load(meada.loader, pagination)`.
    pub async fn execute_loader_module(&mut self, script: impl AsRef<Path>) -> Result<(), RuntimeError> {
        let cwd = std::env::current_dir()?;
        let path = script.as_ref().to_string_lossy();
        let specifier = resolve_path(&path, &cwd)?;
        let specifier_str = specifier.to_string();

        let bootstrap = format!(
            r#"
const mod = await import("{specifier_str}");
const pagination = await meada.loader.currentPagination();
if (!mod.default || typeof mod.default.load !== "function") {{
  throw new Error("loader module must default-export an object with load(session, pagination)");
}}
await mod.default.load(meada.loader, pagination);
"#
        );

        self.execute_script_async("<loader-bootstrap>", bootstrap).await
    }

    pub fn execute_script(
        &mut self,
        name: impl Into<String>,
        source: impl Into<String>,
    ) -> Result<(), RuntimeError> {
        self.js_runtime
            .execute_script(name.into(), source.into())?;
        Ok(())
    }

    pub async fn execute_script_async(
        &mut self,
        name: impl Into<String>,
        source: impl Into<String>,
    ) -> Result<(), RuntimeError> {
        let source = source.into();
        let wrapped = format!(
            "Deno.core.refOpPromise((async () => {{
{source}
}})());"
        );
        self.js_runtime.execute_script(name.into(), wrapped)?;
        self.js_runtime
            .run_event_loop(PollEventLoopOptions::default())
            .await?;
        Ok(())
    }
}
