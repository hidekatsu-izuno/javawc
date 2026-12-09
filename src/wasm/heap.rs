//! Host services for the guest's WasmGC heap.

use wasm_encoder::{
    ComponentBuilder, ComponentExportKind, ComponentTypeRef, ExportKind, InstanceType,
    PrimitiveValType,
};

pub(super) const MODULE: &str = "javawc:runtime/gc";
const INTERFACE: &str = "javawc:runtime/gc@0.1.0";
const INTERFACE_WITH_MEMORY_LIMITS: &str = "javawc:runtime/gc@0.2.0";
pub(super) const FREE_MEMORY: &str = "free-memory";
pub(super) const MAX_MEMORY: &str = "max-memory";

pub(super) fn needs_memory_limits(name: &str) -> bool {
    matches!(name, FREE_MEMORY | MAX_MEMORY)
}

pub(super) fn component_import(
    builder: &mut ComponentBuilder,
    with_memory_limits: bool,
) -> Vec<(&'static str, ExportKind, u32)> {
    let operations = Operation::ALL
        .into_iter()
        .filter(|&op| with_memory_limits || !needs_memory_limits(op.name()));
    let mut instance = InstanceType::new();
    for (index, operation) in operations.clone().enumerate() {
        let result = (operation != Operation::Collect).then_some(PrimitiveValType::S64);
        instance
            .ty()
            .function()
            .params::<_, PrimitiveValType>([])
            .result(result.map(Into::into));
        instance.export(operation.name(), ComponentTypeRef::Func(index as u32));
    }
    let ty = builder.type_instance(None, &instance);
    let interface = if with_memory_limits {
        INTERFACE_WITH_MEMORY_LIMITS
    } else {
        INTERFACE
    };
    let instance = builder.import(interface, ComponentTypeRef::Instance(ty));
    operations
        .map(|operation| {
            let function =
                builder.alias_export(instance, operation.name(), ComponentExportKind::Func);
            (
                operation.name(),
                ExportKind::Func,
                builder.lower_func(None, function, []),
            )
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Operation {
    TotalMemory,
    Collect,
    FreeMemory,
    MaxMemory,
}

impl Operation {
    pub(super) const ALL: [Self; 4] = [
        Self::TotalMemory,
        Self::Collect,
        Self::FreeMemory,
        Self::MaxMemory,
    ];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::TotalMemory => "total-memory",
            Self::Collect => "collect",
            Self::FreeMemory => FREE_MEMORY,
            Self::MaxMemory => MAX_MEMORY,
        }
    }
}
