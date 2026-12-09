//! Canonical WASI 0.2 environment adapter with its own temporary memory.

use wasm_encoder::{
    BlockType, CodeSection, ComponentBuilder, ComponentTypeRef, ConstExpr, CustomSection,
    EntityType, ExportKind, ExportSection, Function, FunctionSection, GlobalSection, GlobalType,
    ImportSection, Instruction as W, Module, PrimitiveValType, TypeSection, ValType,
};
use wit_parser::Resolve;

use crate::wasm::{CompileError, Result, component, launch::REALLOC, memory};

use super::{byte, word};

pub(in crate::wasm) const MODULE: &str = "javawc:runtime/environment";
const INTERFACE: &str = "wasi:cli/environment@0.2.0";

#[derive(Clone, Copy)]
pub(in crate::wasm) enum Host {
    Count,
    Length,
    Word,
}

impl Host {
    pub const ALL: [Self; 3] = [Self::Count, Self::Length, Self::Word];

    pub fn name(self) -> &'static str {
        match self {
            Self::Count => "javawc-environment-count",
            Self::Length => "javawc-environment-length",
            Self::Word => "javawc-environment-word",
        }
    }

    pub fn core_signature(self) -> (&'static [ValType], &'static [ValType]) {
        let params = match self {
            Self::Count => &[][..],
            Self::Length => &[ValType::I32][..],
            Self::Word => &[ValType::I32; 2][..],
        };
        let result = match self {
            Self::Count | Self::Length => &[ValType::I32],
            Self::Word => &[ValType::I64],
        };
        (params, result)
    }

    pub fn component_import(self, builder: &mut ComponentBuilder) -> u32 {
        let (index, mut signature) = builder.type_function(None);
        let names = match self {
            Self::Count => &[][..],
            Self::Length => &["slot"][..],
            Self::Word => &["slot", "offset"][..],
        };
        signature
            .params(names.iter().map(|&name| (name, PrimitiveValType::U32)))
            .result(Some(
                match self {
                    Self::Count | Self::Length => PrimitiveValType::U32,
                    Self::Word => PrimitiveValType::U64,
                }
                .into(),
            ));
        let function = builder.import(self.name(), ComponentTypeRef::Func(index));
        builder.lower_func(None, function, [])
    }
}

pub(in crate::wasm) fn link(app: Vec<u8>, enabled: bool) -> Result<Vec<u8>> {
    if !enabled {
        return Ok(app);
    }
    component::link_adapter(
        app,
        "javawc-environment",
        adapter()?,
        Host::ALL.into_iter().map(Host::name),
    )
}

fn adapter() -> Result<Vec<u8>> {
    let mut resolve = Resolve::default();
    resolve
        .push_str(
            "environment.wit",
            "package wasi:cli@0.2.0;
             interface environment {
                 get-environment: func() -> list<tuple<string, string>>;
             }",
        )
        .map_err(error)?;
    let package = resolve
        .push_str(
            "host.wit",
            "package javawc:runtime;
             world process-environment {
                 import wasi:cli/environment@0.2.0;
                 export javawc-environment-count: func() -> u32;
                 export javawc-environment-length: func(slot: u32) -> u32;
                 export javawc-environment-word: func(slot: u32, offset: u32) -> u64;
             }",
        )
        .map_err(error)?;
    let world = resolve
        .select_world(&[package], Some("process-environment"))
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
    types.ty().function([ValType::I32], []);
    let mut imports = ImportSection::new();
    imports.import(INTERFACE, "get-environment", EntityType::Function(0));
    let mut functions = FunctionSection::new();
    let mut exports = ExportSection::new();
    let mut code = CodeSection::new();
    for (index, (host, function)) in Host::ALL
        .into_iter()
        .zip([count(), length(), load_word()])
        .enumerate()
    {
        let (params, result) = host.core_signature();
        functions.function(types.len());
        types
            .ty()
            .function(params.iter().copied(), result.iter().copied());
        exports.export(host.name(), ExportKind::Func, index as u32 + 1);
        code.function(&function);
    }
    functions.function(types.len());
    types.ty().function([ValType::I32; 4], [ValType::I32]);
    exports.export(REALLOC, ExportKind::Func, 1 + Host::ALL.len() as u32);
    code.function(&memory::realloc(0));

    let mut globals = GlobalSection::new();
    globals.global(
        GlobalType {
            val_type: ValType::I32,
            mutable: true,
            shared: false,
        },
        &ConstExpr::i32_const(memory::START),
    );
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

fn count() -> Function {
    let mut body = Function::new([]);
    memory::reset(&mut body, 0);
    memory::emit(
        &mut body,
        &[
            W::I32Const(0),
            W::Call(0),
            W::I32Const(0),
            W::I32Load(word(4)),
            W::End,
        ],
    );
    body
}

fn field_pointer() -> [W<'static>; 6] {
    // Each tuple is two consecutive canonical strings of eight bytes each.
    [
        W::I32Const(0),
        W::I32Load(word(0)),
        W::LocalGet(0),
        W::I32Const(3),
        W::I32Shl,
        W::I32Add,
    ]
}

fn length() -> Function {
    let mut body = Function::new([]);
    memory::emit(&mut body, &field_pointer());
    memory::emit(&mut body, &[W::I32Load(word(4)), W::End]);
    body
}

fn load_word() -> Function {
    let [offset, pointer, remaining] = [1, 2, 3];
    let mut body = Function::new_with_locals_types([ValType::I32; 2]);
    memory::emit(&mut body, &field_pointer());
    memory::emit(
        &mut body,
        &[
            W::LocalTee(pointer),
            W::I32Load(word(4)),
            W::LocalGet(offset),
            W::I32Sub,
            W::LocalSet(remaining),
            W::LocalGet(pointer),
            W::I32Load(word(0)),
            W::LocalGet(offset),
            W::I32Add,
            W::LocalSet(pointer),
            W::LocalGet(remaining),
            W::I32Const(8),
            W::I32GeU,
            W::If(BlockType::Empty),
            W::LocalGet(pointer),
            W::I64Load(byte()),
            W::Return,
            W::End,
            // Pad the final word without reading bytes beyond the string.
            W::I32Const(8),
            W::I64Const(0),
            W::I64Store(word(0)),
            W::I32Const(8),
            W::LocalGet(pointer),
            W::LocalGet(remaining),
            W::MemoryCopy {
                src_mem: 0,
                dst_mem: 0,
            },
            W::I32Const(8),
            W::I64Load(word(0)),
            W::End,
        ],
    );
    body
}

fn error(cause: impl std::fmt::Display) -> CompileError {
    CompileError::Input(format!("WASI environment adapter: {cause}"))
}
