use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use deno_ast::MediaType;
use deno_ast::ParseParams;
use deno_ast::SourceMapOption;
use deno_core::ModuleLoadOptions;
use deno_core::ModuleLoadReferrer;
use deno_core::ModuleLoadResponse;
use deno_core::ModuleLoader;
use deno_core::ModuleSource;
use deno_core::ModuleSourceCode;
use deno_core::ModuleSpecifier;
use deno_core::ModuleType;
use deno_core::ResolutionKind;
use deno_core::error::ModuleLoaderError;
use deno_core::resolve_import;
use deno_error::JsErrorBox;

type SourceMapStore = Rc<RefCell<HashMap<String, Vec<u8>>>>;

pub struct TypescriptModuleLoader {
    source_maps: SourceMapStore,
    embedded: HashMap<String, String>,
}

impl TypescriptModuleLoader {
    pub fn new() -> Self {
        Self {
            source_maps: Rc::new(RefCell::new(HashMap::new())),
            embedded: HashMap::new(),
        }
    }

    pub fn embedded_module(mut self, specifier: impl Into<String>, source: impl Into<String>) -> Self {
        self.embedded.insert(specifier.into(), source.into());
        self
    }

    pub fn source_maps(&self) -> SourceMapStore {
        self.source_maps.clone()
    }
}

impl Default for TypescriptModuleLoader {
    fn default() -> Self {
        Self::new()
    }
}

impl ModuleLoader for TypescriptModuleLoader {
    fn resolve(
        &self,
        specifier: &str,
        referrer: &str,
        _kind: ResolutionKind,
    ) -> Result<ModuleSpecifier, ModuleLoaderError> {
        resolve_import(specifier, referrer).map_err(JsErrorBox::from_err)
    }

    fn load(
        &self,
        module_specifier: &ModuleSpecifier,
        _maybe_referrer: Option<&ModuleLoadReferrer>,
        _options: ModuleLoadOptions,
    ) -> ModuleLoadResponse {
        let source_maps = self.source_maps.clone();
        let embedded = self.embedded.clone();

        ModuleLoadResponse::Sync(load(source_maps, embedded, module_specifier))
    }

    fn get_source_map(&self, specifier: &str) -> Option<Cow<'_, [u8]>> {
        self.source_maps
            .borrow()
            .get(specifier)
            .map(|v| v.clone().into())
    }
}

fn load(
    source_maps: SourceMapStore,
    embedded: HashMap<String, String>,
    module_specifier: &ModuleSpecifier,
) -> Result<ModuleSource, ModuleLoaderError> {
    let specifier_key = module_specifier.to_string();
    let (media_type, code) = if let Some(source) = embedded.get(&specifier_key) {
        let path = embedded_virtual_path(module_specifier);
        (MediaType::from_path(&path), source.clone())
    } else {
        let path = module_specifier
            .to_file_path()
            .map_err(|_| JsErrorBox::generic("Only file:// and embedded module URLs are supported."))?;
        (MediaType::from_path(&path), std::fs::read_to_string(&path).map_err(JsErrorBox::from_err)?)
    };

    let (module_type, should_transpile) = match media_type {
        MediaType::JavaScript | MediaType::Mjs | MediaType::Cjs => {
            (ModuleType::JavaScript, false)
        }
        MediaType::Jsx => (ModuleType::JavaScript, true),
        MediaType::TypeScript
        | MediaType::Mts
        | MediaType::Cts
        | MediaType::Dts
        | MediaType::Dmts
        | MediaType::Dcts
        | MediaType::Tsx => (ModuleType::JavaScript, true),
        MediaType::Json => (ModuleType::Json, false),
        _ => {
            let extension = embedded_virtual_path(module_specifier)
                .extension()
                .map(|value| value.to_string_lossy().into_owned())
                .unwrap_or_else(|| "unknown".to_string());
            return Err(JsErrorBox::generic(format!(
                "Unknown extension {extension:?}"
            )));
        }
    };

    let code = if should_transpile {
        transpile_typescript(source_maps, module_specifier, media_type, code)?
    } else {
        code
    };

    Ok(ModuleSource::new(
        module_type,
        ModuleSourceCode::String(code.into()),
        module_specifier,
        None,
    ))
}

fn embedded_virtual_path(module_specifier: &ModuleSpecifier) -> PathBuf {
    module_specifier
        .path()
        .split('/')
        .next_back()
        .map(Path::new)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("module.ts"))
}

fn transpile_typescript(
    source_maps: SourceMapStore,
    module_specifier: &ModuleSpecifier,
    media_type: MediaType,
    code: String,
) -> Result<String, ModuleLoaderError> {
    let parsed = deno_ast::parse_module(ParseParams {
        specifier: module_specifier.clone(),
        text: code.into(),
        media_type,
        capture_tokens: false,
        scope_analysis: false,
        maybe_syntax: None,
    })
    .map_err(JsErrorBox::from_err)?;
    let res = parsed
        .transpile(
            &deno_ast::TranspileOptions {
                imports_not_used_as_values: deno_ast::ImportsNotUsedAsValues::Remove,
                decorators: deno_ast::DecoratorsTranspileOption::Ecma,
                ..Default::default()
            },
            &deno_ast::TranspileModuleOptions { module_kind: None },
            &deno_ast::EmitOptions {
                source_map: SourceMapOption::Separate,
                inline_sources: true,
                ..Default::default()
            },
        )
        .map_err(JsErrorBox::from_err)?;
    let res = res.into_source();
    if let Some(source_map) = res.source_map {
        source_maps
            .borrow_mut()
            .insert(module_specifier.to_string(), source_map.into_bytes());
    }
    Ok(res.text)
}
