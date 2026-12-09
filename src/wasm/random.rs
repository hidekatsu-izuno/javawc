//! WASI secure randomness for OpenJDK byte arrays.

use wasm_encoder::{
    CodeSection, ComponentBuilder, ComponentTypeRef, ConstExpr, CustomSection, EntityType,
    ExportKind, ExportSection, Function as WasmFunction, FunctionSection, GlobalSection,
    GlobalType, ImportSection, Instruction as W, MemArg, Module, PrimitiveValType, TypeSection,
    ValType,
};
use wit_parser::Resolve;

use super::{CompileError, Result, component, memory};

pub(super) const MODULE: &str = "javawc:runtime/random";
const WASI: &str = "wasi:random/random@0.2.0";
const FILL: &str = "javawc-random-fill";
const WORD: &str = "javawc-random-word";

pub(super) fn component_exports(
    builder: &mut ComponentBuilder,
) -> [(&'static str, ExportKind, u32); 2] {
    [(FILL, PrimitiveValType::U32), (WORD, PrimitiveValType::U64)].map(|(name, result)| {
        let (ty, mut function) = builder.type_function(None);
        function
            .params([("argument", PrimitiveValType::U32)])
            .result(Some(result.into()));
        let import = builder.import(name, ComponentTypeRef::Func(ty));
        (name, ExportKind::Func, builder.lower_func(None, import, []))
    })
}

pub(super) fn link(component: Vec<u8>, enabled: bool) -> Result<Vec<u8>> {
    if !enabled {
        return Ok(component);
    }
    component::link_adapter(
        component,
        "javawc-random",
        adapter()?,
        [FILL, WORD].into_iter(),
    )
}

fn adapter() -> Result<Vec<u8>> {
    use ValType::{I32, I64};
    let error = |error: anyhow::Error| CompileError::Input(format!("WASI random adapter: {error}"));
    let mut resolve = Resolve::default();
    resolve
        .push_str(
            "random.wit",
            "
        package wasi:random@0.2.0;
        interface random { get-random-bytes: func(len: u64) -> list<u8>; }
    ",
        )
        .map_err(error)?;
    let package = resolve
        .push_str(
            "host.wit",
            "
        package javawc:runtime;
        world random-bytes {
            import wasi:random/random@0.2.0;
            export javawc-random-fill: func(argument: u32) -> u32;
            export javawc-random-word: func(argument: u32) -> u64;
        }
    ",
        )
        .map_err(error)?;
    let world = resolve
        .select_world(&[package], Some("random-bytes"))
        .map_err(error)?;
    let metadata = wit_component::metadata::encode(
        &resolve,
        world,
        wit_component::StringEncoding::UTF8,
        None,
        false,
    )
    .map_err(error)?;

    let mut types = TypeSection::new();
    types.ty().function([I64, I32], []);
    types.ty().function([I32], [I32]);
    types.ty().function([I32], [I64]);
    types.ty().function([I32; 4], [I32]);
    let mut imports = ImportSection::new();
    imports.import(WASI, "get-random-bytes", EntityType::Function(0));
    let mut functions = FunctionSection::new();
    for ty in 1..=3 {
        functions.function(ty);
    }
    let mut exports = ExportSection::new();
    for (index, name) in [FILL, WORD, super::launch::REALLOC].into_iter().enumerate() {
        exports.export(name, ExportKind::Func, index as u32 + 1);
    }
    let mut globals = GlobalSection::new();
    globals.global(
        GlobalType {
            val_type: I32,
            mutable: true,
            shared: false,
        },
        &ConstExpr::i32_const(memory::START),
    );
    let mut fill = WasmFunction::new([]);
    memory::emit(
        &mut fill,
        &[
            W::I32Const(memory::START),
            W::GlobalSet(0),
            W::LocalGet(0),
            W::I64ExtendI32U,
            W::I32Const(0),
            W::Call(0),
            W::I32Const(0),
            W::I32Load(mem(4, 2)),
            W::LocalGet(0),
            W::I32Ne,
            W::End,
        ],
    );
    let mut word = WasmFunction::new([]);
    memory::emit(
        &mut word,
        &[
            W::I32Const(0),
            W::I32Load(mem(0, 2)),
            W::LocalGet(0),
            W::I32Add,
            W::I64Load(mem(0, 0)),
            W::End,
        ],
    );
    let mut code = CodeSection::new();
    code.function(&fill)
        .function(&word)
        .function(&memory::realloc(0));
    let mut module = Module::new();
    module.section(&types).section(&imports).section(&functions);
    memory::growable(&mut module, &mut exports);
    module
        .section(&globals)
        .section(&exports)
        .section(&code)
        .section(&CustomSection {
            name: "component-type".into(),
            data: metadata.into(),
        });
    wit_component::ComponentEncoder::default()
        .module(&module.finish())
        .and_then(|encoder| encoder.validate(true).encode())
        .map_err(error)
}

fn mem(offset: u64, align: u32) -> MemArg {
    MemArg {
        offset,
        align,
        target: wasm_encoder::MemArgTarget::Memory(0),
        ordering: None,
    }
}
