//! OpenJDK Adler-32 and CRC-32 native bindings.

use wasm_encoder::{
    CanonicalOption, ComponentBuilder, ComponentExportKind, ComponentTypeRef, ExportKind,
    ExportSection, InstanceType, MemorySection, MemoryType, Module, PrimitiveValType,
};

pub(super) const MODULE: &str = "javawc:runtime/zip-checksum";
const INTERFACE: &str = "javawc:runtime/zip-checksum@0.1.0";
pub(super) const MEMORY: &str = "memory";
pub(super) const BUFFER: &str = "javawc-checksum-buffer";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Host {
    Byte,
    Bytes,
    Direct,
}

impl Host {
    fn name(self) -> &'static str {
        match self {
            Self::Byte => "update-byte",
            Self::Bytes => "update-bytes",
            Self::Direct => "update-direct",
        }
    }
}

pub(super) struct ComponentBindings {
    scalar: [(&'static str, ExportKind, u32); 2],
    array: u32,
}

pub(super) fn component_import(builder: &mut ComponentBuilder) -> ComponentBindings {
    use PrimitiveValType::{S32, S64, U8};

    let mut types = InstanceType::new();
    types.ty().defined_type().list(U8);
    types
        .ty()
        .function()
        .params([("algorithm", S32), ("checksum", S32), ("byte", S32)])
        .result(Some(S32.into()));
    types
        .ty()
        .function()
        .params([
            ("algorithm", S32),
            ("checksum", S32),
            ("address", S64),
            ("offset", S32),
            ("length", S32),
        ])
        .result(Some(S32.into()));
    types
        .ty()
        .function()
        .params([
            ("algorithm", S32.into()),
            ("checksum", S32.into()),
            ("data", wasm_encoder::ComponentValType::Type(0)),
        ])
        .result(Some(S32.into()));
    types.export(Host::Byte.name(), ComponentTypeRef::Func(1));
    types.export(Host::Direct.name(), ComponentTypeRef::Func(2));
    types.export(Host::Bytes.name(), ComponentTypeRef::Func(3));
    let types = builder.type_instance(None, &types);
    let instance = builder.import(INTERFACE, ComponentTypeRef::Instance(types));
    let scalar = [Host::Byte, Host::Direct].map(|host| {
        let function = builder.alias_export(instance, host.name(), ComponentExportKind::Func);
        (
            host.name(),
            ExportKind::Func,
            builder.lower_func(None, function, []),
        )
    });
    let array = builder.alias_export(instance, Host::Bytes.name(), ComponentExportKind::Func);
    ComponentBindings { scalar, array }
}

pub(super) fn component_instance(
    builder: &mut ComponentBuilder,
    functions: &ComponentBindings,
    uses_buffer: bool,
) -> u32 {
    let mut exports = functions.scalar.to_vec();
    if uses_buffer {
        let mut module = Module::new();
        let mut memories = MemorySection::new();
        memories.memory(memory_type(None));
        memories.memory(memory_type(Some(1)));
        let mut names = ExportSection::new();
        names.export(MEMORY, ExportKind::Memory, 0);
        names.export(BUFFER, ExportKind::Memory, BUFFER_INDEX);
        module.section(&memories).section(&names);
        let module = builder.core_module(None, &module);
        let memory = builder.core_instantiate(None, module, []);
        let primary = builder.core_alias_export(None, memory, MEMORY, ExportKind::Memory);
        let buffer = builder.core_alias_export(None, memory, BUFFER, ExportKind::Memory);
        let name = Host::Bytes.name();
        let function = builder.lower_func(None, functions.array, [CanonicalOption::Memory(buffer)]);
        exports.extend([
            (MEMORY, ExportKind::Memory, primary),
            (BUFFER, ExportKind::Memory, buffer),
            (name, ExportKind::Func, function),
        ]);
    }
    builder.core_instantiate_exports(None, exports)
}

const BUFFER_INDEX: u32 = 1;

fn memory_type(maximum: Option<u64>) -> MemoryType {
    MemoryType {
        minimum: 1,
        maximum,
        memory64: false,
        shared: false,
        page_size_log2: None,
    }
}
