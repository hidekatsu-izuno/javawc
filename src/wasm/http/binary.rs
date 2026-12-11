//! Packages a WasmGC servlet deployment behind a WASI HTTP resource boundary.

use wasm_encoder::{
    CodeSection, ComponentSection, CustomSection, EntityType, ExportKind, ExportSection, Function,
    FunctionSection, ImportSection, Module, TypeSection, ValType,
};
use wasmparser::{Parser, Payload};
use wit_parser::Resolve;

use super::{HANDLER, http_error, mark_servlet_deployment};
use crate::wasm::{Result, archive_runtime::SERVLET_SECTION};

const CORE_SECTION: &str = "javawc.servlet-wasmgc";
pub const BINARY_SERVLET_RUNTIME: &str = "javawc:servlet-runtime/handler@0.1.0";

/// Wraps a compiled binary WAR in a WASI HTTP 0.2 component. The component
/// requires the JavaWC Rust runtime to execute its embedded WasmGC deployment.
pub fn binary_servlet_component(core: &[u8]) -> Result<Vec<u8>> {
    if !Parser::is_core_wasm(core)
        || !Parser::new(0)
            .parse_all(core)
            .map_while(std::result::Result::ok)
            .any(|payload| matches!(payload, Payload::CustomSection(section) if section.name() == SERVLET_SECTION))
    {
        return Err(http_error("expected a compiled binary Servlet deployment"));
    }

    let mut resolve = Resolve::default();
    resolve
        .push_str("io.wit", include_str!("io.wit"))
        .map_err(http_error)?;
    resolve
        .push_str("types.wit", include_str!("types.wit"))
        .map_err(http_error)?;
    let package = resolve
        .push_str("binary.wit", include_str!("binary.wit"))
        .map_err(http_error)?;
    let world = resolve
        .select_world(&[package], Some("binary-servlet"))
        .map_err(http_error)?;
    let metadata = wit_component::metadata::encode(
        &resolve,
        world,
        wit_component::StringEncoding::UTF8,
        None,
        false,
    )
    .map_err(http_error)?;

    let mut types = TypeSection::new();
    types.ty().function([ValType::I32; 2], []);
    let mut imports = ImportSection::new();
    imports.import(BINARY_SERVLET_RUNTIME, "handle", EntityType::Function(0));
    let mut functions = FunctionSection::new();
    functions.function(0);
    let mut exports = ExportSection::new();
    exports.export(HANDLER, ExportKind::Func, 1);
    let mut handle = Function::new([]);
    handle
        .instructions()
        .local_get(0)
        .local_get(1)
        .call(0)
        .end();
    let mut code = CodeSection::new();
    code.function(&handle);
    let mut module = Module::new();
    module
        .section(&types)
        .section(&imports)
        .section(&functions)
        .section(&exports)
        .section(&code)
        .section(&CustomSection {
            name: "component-type".into(),
            data: metadata.into(),
        });
    let mut component = wit_component::ComponentEncoder::default()
        .module(&module.finish())
        .map_err(http_error)?
        .validate(true)
        .encode()
        .map_err(http_error)?;
    mark_servlet_deployment(&mut component, &[]);
    CustomSection {
        name: CORE_SECTION.into(),
        data: core.into(),
    }
    .append_to_component(&mut component);
    Ok(component)
}

/// Returns the original core deployment bundled in a binary Servlet component.
pub fn binary_servlet_component_core(bytes: &[u8]) -> Option<&[u8]> {
    if !Parser::is_component(bytes) {
        return None;
    }
    let mut depth = 0;
    for payload in Parser::new(0)
        .parse_all(bytes)
        .map_while(std::result::Result::ok)
    {
        match payload {
            Payload::ModuleSection { .. } | Payload::ComponentSection { .. } => depth += 1,
            Payload::End(_) if depth > 0 => depth -= 1,
            Payload::CustomSection(section) if depth == 0 && section.name() == CORE_SECTION => {
                return Some(section.data());
            }
            _ => {}
        }
    }
    None
}
