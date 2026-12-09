//! Component Model adapters for scalar Java entry points and native bindings.

use std::collections::{HashMap, HashSet};

use wasm_compose::graph::{Component, CompositionGraph, EncodeOptions, InstanceId};
use wasm_encoder::{ComponentFuncTypeEncoder, PrimitiveValType};
use wasmparser::{ComponentExternalKind, Encoding, Parser, Payload};

use super::{CompileError, Result, launch};

pub(super) fn encode_signature(
    encoder: &mut ComponentFuncTypeEncoder<'_>,
    params: &[PrimitiveValType],
    result: Option<PrimitiveValType>,
) {
    let names: Vec<_> = (0..params.len()).map(|i| format!("arg{i}")).collect();
    encoder.params(names.iter().map(String::as_str).zip(params.iter().copied()));
    encoder.result(result.map(Into::into));
}

pub(super) fn normalized(name: &str) -> Result<String> {
    let name = name
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>()
        .join("-");
    if name.is_empty()
        || !name
            .split('-')
            .all(|part| part.starts_with(|c: char| c.is_ascii_lowercase()))
    {
        return Err(CompileError::Input(format!(
            "cannot represent {name:?} as a component function name"
        )));
    }
    Ok(name)
}

pub(super) fn link_adapter(
    app: Vec<u8>,
    name: &str,
    bytes: Vec<u8>,
    functions: impl Iterator<Item = &'static str>,
) -> Result<Vec<u8>> {
    let mut validator = super::component_validator();
    let app = Component::from_bytes(&mut validator, "java-application", app).map_err(link_error)?;
    let adapter = Component::from_bytes(&mut validator, name, bytes).map_err(link_error)?;
    let bindings: Vec<_> = functions
        .map(|name| {
            let (import, _) = app
                .import_by_name(name)
                .ok_or_else(|| link_error(format!("missing application import {name}")))?;
            let (export, _, _) = adapter
                .export_by_name(name)
                .ok_or_else(|| link_error(format!("missing adapter export {name}")))?;
            Ok((import, export))
        })
        .collect::<Result<_>>()?;
    let mut graph = CompositionGraph::new();
    let app = graph.add_component(app).map_err(link_error)?;
    let adapter = graph.add_component(adapter).map_err(link_error)?;
    let app = graph.instantiate(app).map_err(link_error)?;
    let adapter = graph.instantiate(adapter).map_err(link_error)?;
    for (import, export) in bindings {
        graph
            .connect(adapter, Some(export), app, import)
            .map_err(link_error)?;
    }
    encode_graph(&graph, app).map_err(link_error)
}

/// Links separately compiled Java components by their canonical ABI functions.
///
/// Dependencies are instantiated in the supplied order. A binding to core
/// import `provider#Example.method` is linked to `example-method` from the
/// component registered under `provider`.
pub fn link_components(app: &[u8], dependencies: &[(&str, &[u8])]) -> Result<Vec<u8>> {
    let mut graph = CompositionGraph::new();
    let mut validator = super::component_validator();
    let mut exports = HashMap::new();
    let mut modules = HashSet::new();
    for (ordinal, &(module, bytes)) in dependencies.iter().enumerate() {
        if !modules.insert(normalized(module)?) {
            return Err(CompileError::Input(format!(
                "duplicate component dependency {module}"
            )));
        }
        let dependency =
            Component::from_bytes(&mut validator, format!("dependency-{ordinal}"), bytes)
                .map_err(link_error)?;
        let info = inspect(bytes)?;
        let (instance, indices) = instantiate(&mut graph, dependency, &info, &exports)?;
        for (name, index) in info.exports.into_iter().zip(indices) {
            let key = normalized(&format!("{module}-{name}"))?;
            if exports.insert(key.clone(), (instance, index)).is_some() {
                return Err(CompileError::Input(format!(
                    "ambiguous component binding {key}"
                )));
            }
        }
    }

    let application =
        Component::from_bytes(&mut validator, "java-application", app).map_err(link_error)?;
    let (instance, _) = instantiate(&mut graph, application, &inspect(app)?, &exports)?;
    encode_graph(&graph, instance).map_err(link_error)
}

pub(super) fn encode_graph(
    graph: &CompositionGraph<'_>,
    export: InstanceId,
) -> anyhow::Result<Vec<u8>> {
    let bytes = graph.encode(EncodeOptions {
        define_components: true,
        export: Some(export),
        // The graph defaults to standard Wasm features. Use the same feature
        // set as the input validation for scheduler-enabled core modules.
        validate: false,
    })?;
    super::component_validator().validate_all(&bytes)?;
    Ok(bytes)
}

fn instantiate<'a>(
    graph: &mut CompositionGraph<'a>,
    component: Component<'a>,
    info: &Interface<'_>,
    exports: &HashMap<String, (InstanceId, wasm_compose::graph::ExportIndex)>,
) -> Result<(InstanceId, Vec<wasm_compose::graph::ExportIndex>)> {
    let ports = info
        .exports
        .iter()
        .map(|name| component.export_by_name(name).unwrap().0)
        .collect();
    let mut edges = Vec::new();
    for &name in &info.imports {
        let (provider, export) = exports
            .get(name)
            .copied()
            .ok_or_else(|| CompileError::Input(format!("unresolved component import {name}")))?;
        let (import, _) = component.import_by_name(name).unwrap();
        edges.push((provider, export, import));
    }
    let index = graph.add_component(component).map_err(link_error)?;
    let instance = graph.instantiate(index).map_err(link_error)?;
    for (provider, export, import) in edges {
        graph
            .connect(provider, Some(export), instance, import)
            .map_err(link_error)?;
    }
    Ok((instance, ports))
}

#[derive(Default)]
struct Interface<'a> {
    imports: Vec<&'a str>,
    exports: Vec<&'a str>,
}

fn inspect(bytes: &[u8]) -> Result<Interface<'_>> {
    let mut interface = Interface::default();
    let mut depth = 0;
    for event in Parser::new(0).parse_all(bytes) {
        match event.map_err(invalid_component)? {
            Payload::Version {
                encoding: Encoding::Module,
                ..
            } if depth == 0 => {
                return Err(CompileError::Input(
                    "expected a component, received a core Wasm module".into(),
                ));
            }
            Payload::ModuleSection { .. } | Payload::ComponentSection { .. } => depth += 1,
            Payload::End(_) if depth > 0 => depth -= 1,
            Payload::ComponentImportSection(section) if depth == 0 => {
                for item in section {
                    let item = item.map_err(invalid_component)?;
                    let name = item.name.name;
                    match item.ty {
                        wasmparser::ComponentTypeRef::Func(_) => interface.imports.push(name),
                        wasmparser::ComponentTypeRef::Instance(_) if name.starts_with("wasi:") => {}
                        _ => {
                            return Err(CompileError::Input(
                                "automatic linking supports function imports and WASI interfaces"
                                    .into(),
                            ));
                        }
                    }
                }
            }
            Payload::ComponentExportSection(section) if depth == 0 => {
                for item in section {
                    let item = item.map_err(invalid_component)?;
                    if item.kind == ComponentExternalKind::Instance
                        && item.name.name == launch::component::RUN_INTERFACE
                    {
                        continue;
                    }
                    if item.kind != ComponentExternalKind::Func {
                        return Err(CompileError::Input(
                            "automatic linking currently supports function exports".into(),
                        ));
                    }
                    interface.exports.push(item.name.name);
                }
            }
            _ => {}
        }
    }
    Ok(interface)
}

pub(super) fn validate(bytes: Vec<u8>) -> Result<Vec<u8>> {
    super::component_validator()
        .validate_all(&bytes)
        .map_err(invalid_component)?;
    Ok(bytes)
}

fn invalid_component(error: wasmparser::BinaryReaderError) -> CompileError {
    CompileError::Input(format!("invalid WebAssembly component: {error}"))
}

fn link_error(error: impl std::fmt::Display) -> CompileError {
    CompileError::Input(format!("unable to link Java components: {error}"))
}
