use std::collections::HashMap;
use std::rc::Rc;

use deno_core::Extension;
use deno_core::JsRuntime;
use deno_core::OpState;
use deno_core::RuntimeOptions;

use crate::error::RuntimeError;
use crate::module_loader::TypescriptModuleLoader;
use crate::ops::meada_runtime;
use crate::runtime::MeadaRuntime;

pub struct RuntimeBuilder {
    extensions: Vec<Extension>,
    op_state: Option<Box<dyn FnOnce(&mut OpState) + Send>>,
    embedded_modules: HashMap<String, String>,
}

impl RuntimeBuilder {
    pub fn new() -> Self {
        Self {
            extensions: Vec::new(),
            op_state: None,
            embedded_modules: HashMap::new(),
        }
    }

    pub fn extension(mut self, ext: Extension) -> Self {
        self.extensions.push(ext);
        self
    }

    pub fn extensions(mut self, exts: impl IntoIterator<Item = Extension>) -> Self {
        self.extensions.extend(exts);
        self
    }

    pub fn embedded_module(
        mut self,
        specifier: impl Into<String>,
        source: impl Into<String>,
    ) -> Self {
        self.embedded_modules
            .insert(specifier.into(), source.into());
        self
    }

    pub fn op_state<F>(mut self, f: F) -> Self
    where
        F: FnOnce(&mut OpState) + Send + 'static,
    {
        self.op_state = Some(Box::new(f));
        self
    }

    pub fn build(self) -> Result<MeadaRuntime, RuntimeError> {
        let mut module_loader = TypescriptModuleLoader::new();
        for (specifier, source) in self.embedded_modules {
            module_loader = module_loader.embedded_module(specifier, source);
        }
        let source_maps = module_loader.source_maps();

        let mut extensions = vec![meada_runtime::init()];
        extensions.extend(self.extensions);

        let js_runtime = JsRuntime::new(RuntimeOptions {
            module_loader: Some(Rc::new(module_loader)),
            extensions,
            ..Default::default()
        });

        if let Some(op_state) = self.op_state {
            let state = js_runtime.op_state();
            op_state(&mut state.borrow_mut());
        }

        Ok(MeadaRuntime {
            js_runtime,
            _source_maps: source_maps,
        })
    }
}

impl Default for RuntimeBuilder {
    fn default() -> Self {
        Self::new()
    }
}
