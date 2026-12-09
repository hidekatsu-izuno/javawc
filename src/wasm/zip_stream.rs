//! Source-level JNI substitutions for OpenJDK's zlib streams.

use wasm_encoder::{
    CanonicalOption, CodeSection, ComponentBuilder, ComponentExportKind, ComponentTypeRef,
    ComponentValType, ExportKind, ExportSection, Function as WasmFunction, FunctionSection,
    InstanceType, Instruction as W, MemorySection, MemoryType, Module, PrimitiveValType,
    TypeSection, ValType,
};

use super::memory;

pub(super) const MODULE: &str = "javawc:runtime/zip-stream";
const INTERFACE: &str = "javawc:runtime/zip-stream@0.1.0";
pub(super) const MEMORY: &str = "memory";
pub(super) const BUFFER: &str = "javawc-zip-stream-buffer";

#[derive(Clone, Copy)]
enum Host {
    Open,
    Adler,
    Reset,
    Close,
    Dictionary,
    Step,
}

impl Host {
    const ALL: [Self; 6] = [
        Self::Open,
        Self::Adler,
        Self::Reset,
        Self::Close,
        Self::Dictionary,
        Self::Step,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Adler => "adler",
            Self::Reset => "reset",
            Self::Close => "close",
            Self::Dictionary => "dictionary",
            Self::Step => "step",
        }
    }
}

pub(super) fn memory_type(maximum: Option<u64>) -> MemoryType {
    MemoryType {
        minimum: 1,
        maximum,
        memory64: false,
        shared: false,
        page_size_log2: None,
    }
}

pub(super) struct ComponentBindings {
    scalar: [(&'static str, ExportKind, u32); 4],
    dictionary: u32,
    step: u32,
}

pub(super) fn component_import(builder: &mut ComponentBuilder) -> ComponentBindings {
    use PrimitiveValType::{S32, S64, U8};
    let mut ty = InstanceType::new();
    ty.ty().defined_type().list(U8);
    ty.ty()
        .defined_type()
        .tuple([S64.into(), S32.into(), ComponentValType::Type(0)]);
    ty.ty()
        .function()
        .params([
            ("inflate", S32),
            ("level", S32),
            ("strategy", S32),
            ("nowrap", S32),
        ])
        .result(Some(S64.into()));
    for result in [Some(S32.into()), Some(S32.into()), None] {
        ty.ty()
            .function()
            .params([("id", S64), ("inflate", S32)])
            .result(result);
    }
    let input = [
        ("mode", S32.into()),
        ("id", S64.into()),
        ("input", ComponentValType::Type(0)),
        ("address", S64.into()),
        ("length", S32.into()),
    ];
    ty.ty().function().params(input).result(Some(S32.into()));
    let [mode, id, data, address, length] = input;
    ty.ty()
        .function()
        .params([
            mode,
            id,
            data,
            address,
            length,
            ("target", S64.into()),
            ("capacity", S32.into()),
            ("flush", S32.into()),
            ("params", S32.into()),
        ])
        .result(Some(ComponentValType::Type(1)));
    for (index, host) in Host::ALL.into_iter().enumerate() {
        ty.export(host.name(), ComponentTypeRef::Func(index as u32 + 2));
    }
    let ty = builder.type_instance(None, &ty);
    let instance = builder.import(INTERFACE, ComponentTypeRef::Instance(ty));
    let scalar = [Host::Open, Host::Adler, Host::Reset, Host::Close].map(|host| {
        let function = builder.alias_export(instance, host.name(), ComponentExportKind::Func);
        (
            host.name(),
            ExportKind::Func,
            builder.lower_func(None, function, []),
        )
    });
    let dictionary =
        builder.alias_export(instance, Host::Dictionary.name(), ComponentExportKind::Func);
    let step = builder.alias_export(instance, Host::Step.name(), ComponentExportKind::Func);
    ComponentBindings {
        scalar,
        dictionary,
        step,
    }
}

pub(super) fn component_instance(
    builder: &mut ComponentBuilder,
    functions: &ComponentBindings,
) -> u32 {
    let memory = builder.core_module(None, &buffer_module());
    let memory = builder.core_instantiate(None, memory, []);
    let primary = builder.core_alias_export(None, memory, MEMORY, ExportKind::Memory);
    let buffer = builder.core_alias_export(None, memory, BUFFER, ExportKind::Memory);
    let realloc = builder.core_alias_export(None, memory, "cabi_realloc", ExportKind::Func);
    let dictionary = builder.lower_func(
        None,
        functions.dictionary,
        [CanonicalOption::Memory(buffer)],
    );
    let step = builder.lower_func(
        None,
        functions.step,
        [
            CanonicalOption::Memory(buffer),
            CanonicalOption::Realloc(realloc),
        ],
    );
    let mut exports = functions.scalar.to_vec();
    exports.extend([
        (MEMORY, ExportKind::Memory, primary),
        (BUFFER, ExportKind::Memory, buffer),
        (Host::Dictionary.name(), ExportKind::Func, dictionary),
        (Host::Step.name(), ExportKind::Func, step),
    ]);
    builder.core_instantiate_exports(None, exports)
}

fn buffer_module() -> Module {
    use ValType::I32;
    let mut module = Module::new();
    let mut types = TypeSection::new();
    let mut funcs = FunctionSection::new();
    let mut memories = MemorySection::new();
    let mut exports = ExportSection::new();
    let mut code = CodeSection::new();
    types.ty().function([I32; 4], [I32]);
    funcs.function(0);
    memories.memory(memory_type(None));
    memories.memory(memory_type(None));
    exports.export(MEMORY, ExportKind::Memory, 0);
    exports.export(BUFFER, ExportKind::Memory, 1);
    exports.export("cabi_realloc", ExportKind::Func, 0);
    // Canonical lowering allocates one list after the host has finished with
    // the input slice. The fixed start leaves room for the result tuple.
    let mut realloc = WasmFunction::new([(1, I32)]);
    memory::emit(
        &mut realloc,
        &[
            W::LocalGet(3),
            W::I32Const(DATA - 1),
            W::I32Add,
            W::LocalSet(4),
        ],
    );
    memory::emit(&mut realloc, &memory::grow_to_in(4, 1));
    memory::emit(&mut realloc, &[W::I32Const(DATA), W::End]);
    code.function(&realloc);
    module
        .section(&types)
        .section(&funcs)
        .section(&memories)
        .section(&exports)
        .section(&code);
    module
}

const DATA: i32 = 32;
