//! WASI command and named Component Model entry points for Java main methods.

use std::collections::HashSet;

use wasm_encoder::{
    BlockType, CanonicalOption, CodeSection, ComponentBuilder, ComponentExportKind,
    ComponentTypeRef, ComponentValType, EntityType, ExportKind, ExportSection, Function,
    FunctionSection, ImportSection, InstanceType, Instruction as W, MemArg, MemoryType, Module,
    ModuleArg, PrimitiveValType, TypeSection, ValType,
};

use super::super::{CompileError, Result, component::normalized, memory};
use super::{REALLOC, core_entry};

pub(in crate::wasm) const RUN_INTERFACE: &str = "wasi:cli/run@0.2.0";
const ENVIRONMENT: &str = "wasi:cli/environment@0.2.0";
const GET_ARGUMENTS: &str = "get-arguments";
const RUN: &str = "run";

#[derive(Clone, Copy)]
struct Arguments {
    list: u32,
    memory: u32,
    realloc: u32,
}

impl Arguments {
    fn options(self) -> [CanonicalOption; 3] {
        [
            CanonicalOption::Memory(self.memory),
            CanonicalOption::Realloc(self.realloc),
            CanonicalOption::UTF8,
        ]
    }
}

pub(in crate::wasm) fn export<'a>(
    component: &mut ComponentBuilder,
    instance: u32,
    entries: impl ExactSizeIterator<Item = (&'a str, bool)>,
    default_entry: Option<usize>,
    names: &mut HashSet<String>,
) -> Result<()> {
    let mut list_arguments = None;
    for (ordinal, (name, has_arguments)) in entries.enumerate() {
        let core = component.core_alias_export(None, instance, &core_entry(name), ExportKind::Func);
        let name = normalized(name)?;
        if !names.insert(name.clone()) {
            return Err(CompileError::Input(format!(
                "duplicate component export name {name}"
            )));
        }
        let arguments = has_arguments.then(|| {
            *list_arguments.get_or_insert_with(|| {
                let memory =
                    component.core_alias_export(None, instance, "memory", ExportKind::Memory);
                let realloc =
                    component.core_alias_export(None, instance, REALLOC, ExportKind::Func);
                let (list, ty) = component.type_defined(None);
                ty.list(PrimitiveValType::String);
                Arguments {
                    list,
                    memory,
                    realloc,
                }
            })
        });
        let (ty, mut signature) = component.type_function(None);
        let lifted = if let Some(arguments) = arguments {
            signature
                .params([("args", ComponentValType::Type(arguments.list))])
                .result(None);
            component.lift_func(None, core, ty, arguments.options())
        } else {
            signature.params::<_, PrimitiveValType>([]).result(None);
            component.lift_func(None, core, ty, [])
        };
        component.export(name.as_str(), ComponentExportKind::Func, lifted, None);
        if default_entry == Some(ordinal) {
            export_wasi_command(component, core, arguments);
        }
    }
    Ok(())
}

fn export_wasi_command(component: &mut ComponentBuilder, entry: u32, arguments: Option<Arguments>) {
    let mut imports = vec![("main", ExportKind::Func, entry)];
    if let Some(arguments) = arguments {
        let mut environment = InstanceType::new();
        environment
            .ty()
            .defined_type()
            .list(PrimitiveValType::String);
        environment
            .ty()
            .function()
            .params::<_, PrimitiveValType>([])
            .result(Some(ComponentValType::Type(0)));
        environment.export(GET_ARGUMENTS, ComponentTypeRef::Func(1));
        let ty = component.type_instance(None, &environment);
        let environment = component.import(ENVIRONMENT, ComponentTypeRef::Instance(ty));
        let get = component.alias_export(environment, GET_ARGUMENTS, ComponentExportKind::Func);
        let get = component.lower_func(None, get, arguments.options());
        imports.push((GET_ARGUMENTS, ExportKind::Func, get));
        imports.push(("memory", ExportKind::Memory, arguments.memory));
    }

    let adapter = component.core_module(None, &command_adapter(arguments.is_some()));
    let imports = component.core_instantiate_exports(None, imports);
    let instance =
        component.core_instantiate(None, adapter, [("java", ModuleArg::Instance(imports))]);
    let core_run = component.core_alias_export(None, instance, RUN, ExportKind::Func);
    let ty = run_type(component);
    let run = component.lift_func(None, core_run, ty, []);

    let mut interface = ComponentBuilder::default();
    let ty = run_type(&mut interface);
    let func = interface.import(RUN, ComponentTypeRef::Func(ty));
    interface.export(RUN, ComponentExportKind::Func, func, None);
    let interface = component.component(None, interface);
    let interface = component.instantiate(None, interface, [(RUN, ComponentExportKind::Func, run)]);
    component.export(
        RUN_INTERFACE,
        ComponentExportKind::Instance,
        interface,
        None,
    );
}

fn run_type(component: &mut ComponentBuilder) -> u32 {
    let (result, ty) = component.type_defined(None);
    ty.result(None, None);
    let (run, mut ty) = component.type_function(None);
    ty.params::<_, PrimitiveValType>([])
        .result(Some(ComponentValType::Type(result)));
    run
}

fn command_adapter(has_arguments: bool) -> Module {
    let mut types = TypeSection::new();
    let mut imports = ImportSection::new();
    let mut body = Function::new_with_locals_types(has_arguments.then_some(ValType::I32));
    let main_params = if has_arguments {
        &[ValType::I32; 2][..]
    } else {
        &[]
    };
    types.ty().function(main_params.iter().copied(), []);
    imports.import("java", "main", EntityType::Function(0));
    let mut imported = 1;
    if has_arguments {
        types.ty().function([ValType::I32], []);
        imports.import("java", GET_ARGUMENTS, EntityType::Function(1));
        imports.import(
            "java",
            "memory",
            EntityType::Memory(MemoryType {
                minimum: 1,
                maximum: None,
                memory64: false,
                shared: false,
                page_size_log2: None,
            }),
        );
        imported += 1;

        // Use reserved memory for the returned list and omit the host's executable name.
        let word = |offset| MemArg {
            offset,
            align: 2,
            target: wasm_encoder::MemArgTarget::Memory(0),
            ordering: None,
        };
        memory::emit(
            &mut body,
            &[
                W::I32Const(0),
                W::Call(1),
                W::I32Const(0),
                W::I32Load(word(4)),
                W::LocalTee(0),
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::I32Load(word(0)),
                W::I32Const(8),
                W::I32Add,
                W::LocalGet(0),
                W::I32Const(1),
                W::I32Sub,
                W::Call(0),
                W::Else,
                W::I32Const(0),
                W::I32Const(0),
                W::Call(0),
                W::End,
            ],
        );
    } else {
        body.instruction(&W::Call(0));
    }
    memory::emit(&mut body, &[W::I32Const(0), W::End]);
    types.ty().function([], [ValType::I32]);
    let mut functions = FunctionSection::new();
    functions.function(imported);
    let mut exports = ExportSection::new();
    exports.export(RUN, ExportKind::Func, imported);
    let mut code = CodeSection::new();
    code.function(&body);
    let mut module = Module::new();
    module
        .section(&types)
        .section(&imports)
        .section(&functions)
        .section(&exports)
        .section(&code);
    module
}
