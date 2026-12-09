//! Host terminal echo control for the embedded CLI.

use wasm_encoder::{
    ComponentBuilder, ComponentExportKind, ComponentTypeRef, ExportKind, InstanceType,
    PrimitiveValType,
};

pub(in crate::wasm) const MODULE: &str = "javawc:runtime/terminal-echo";
const INTERFACE: &str = "javawc:runtime/terminal-echo@0.1.0";
const ECHO: &str = "set-echo";

pub(in crate::wasm) fn component_instance(builder: &mut ComponentBuilder) -> u32 {
    let mut ty = InstanceType::new();
    ty.ty()
        .function()
        .params([("on", PrimitiveValType::S32)])
        .result(Some(PrimitiveValType::S32.into()));
    ty.export(ECHO, ComponentTypeRef::Func(0));
    let ty = builder.type_instance(None, &ty);
    let instance = builder.import(INTERFACE, ComponentTypeRef::Instance(ty));
    let function = builder.alias_export(instance, ECHO, ComponentExportKind::Func);
    let function = builder.lower_func(None, function, []);
    builder.core_instantiate_exports(None, [(ECHO, ExportKind::Func, function)])
}
