//! Native bindings for the platform settings used by OpenJDK TimeZone.

use wasm_encoder::{
    ComponentBuilder, ComponentExportKind, ComponentTypeRef, ExportKind, InstanceType,
    PrimitiveValType,
};

pub(super) const MODULE: &str = "javawc:runtime/time-zone";
const INTERFACE: &str = "javawc:runtime/time-zone@0.1.0";

pub(super) fn component_instance(builder: &mut ComponentBuilder) -> u32 {
    use PrimitiveValType::{S32, U64};
    let mut ty = InstanceType::new();
    ty.ty()
        .function()
        .params([("offset-only", S32), ("compact", S32)])
        .result(Some(S32.into()));
    ty.ty()
        .function()
        .params([("offset", S32)])
        .result(Some(U64.into()));
    ty.export("start", ComponentTypeRef::Func(0));
    ty.export("word", ComponentTypeRef::Func(1));
    let ty = builder.type_instance(None, &ty);
    let instance = builder.import(INTERFACE, ComponentTypeRef::Instance(ty));
    let exports = ["start", "word"].map(|name| {
        let function = builder.alias_export(instance, name, ComponentExportKind::Func);
        (
            name,
            ExportKind::Func,
            builder.lower_func(None, function, []),
        )
    });
    builder.core_instantiate_exports(None, exports)
}
