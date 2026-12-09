//! Terminal queries used by OpenJDK's java.io.Console.

pub(in crate::wasm) mod echo;

use wasm_encoder::{
    BlockType, CodeSection, ComponentBuilder, ComponentTypeRef, CustomSection, EntityType,
    ExportKind, ExportSection, Function as WasmFunction, FunctionSection, ImportSection,
    Instruction as W, Module, PrimitiveValType, TypeSection, ValType,
};
use wit_parser::Resolve;

use crate::wasm::{CompileError, Result, component, memory};

use super::mem;

pub(in crate::wasm) const MODULE: &str = "javawc:runtime/terminal";
pub(in crate::wasm) const QUERY: &str = "javawc-terminal-query";
// An aligned Preview 1 fdstat occupies 24 bytes below the standard I/O arena.

pub(in crate::wasm) fn component_import(builder: &mut ComponentBuilder) -> u32 {
    let (ty, mut signature) = builder.type_function(None);
    component::encode_signature(
        &mut signature,
        &[PrimitiveValType::S32],
        Some(PrimitiveValType::S32),
    );
    let function = builder.import(QUERY, ComponentTypeRef::Func(ty));
    builder.lower_func(None, function, [])
}

pub(in crate::wasm) fn link(app: Vec<u8>, enabled: bool) -> Result<Vec<u8>> {
    if enabled {
        component::link_adapter(app, "javawc-terminal", build()?, std::iter::once(QUERY))
    } else {
        Ok(app)
    }
}

const TERMINALS: &str = r#"
package wasi:cli@0.2.0;

interface terminal-input { resource terminal-input; }
interface terminal-output { resource terminal-output; }

interface terminal-stdin {
    use terminal-input.{terminal-input};
    get-terminal-stdin: func() -> option<terminal-input>;
}
interface terminal-stdout {
    use terminal-output.{terminal-output};
    get-terminal-stdout: func() -> option<terminal-output>;
}
interface terminal-stderr {
    use terminal-output.{terminal-output};
    get-terminal-stderr: func() -> option<terminal-output>;
}
"#;

const WORLD: &str = r#"
package javawc:terminal;

world host {
    import wasi:cli/terminal-input@0.2.0;
    import wasi:cli/terminal-output@0.2.0;
    import wasi:cli/terminal-stdin@0.2.0;
    import wasi:cli/terminal-stdout@0.2.0;
    import wasi:cli/terminal-stderr@0.2.0;

    export javawc-terminal-query: func(arg0: s32) -> s32;
}
"#;

fn build() -> Result<Vec<u8>> {
    let mut resolve = Resolve::default();
    resolve.push_str("terminal.wit", TERMINALS).map_err(error)?;
    let package = resolve
        .push_str("terminal-host.wit", WORLD)
        .map_err(error)?;
    let world = resolve
        .select_world(&[package], Some("host"))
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
    types.ty().function([ValType::I32], [ValType::I32]);
    let mut imports = ImportSection::new();
    let streams = ["stdin", "stdout", "stderr"];
    for stream in streams {
        imports.import(
            &format!("wasi:cli/terminal-{stream}@0.2.0"),
            &format!("get-terminal-{stream}"),
            EntityType::Function(0),
        );
    }
    let first_drop = imports.len();
    for direction in ["input", "output"] {
        imports.import(
            &format!("wasi:cli/terminal-{direction}@0.2.0"),
            &format!("[resource-drop]terminal-{direction}"),
            EntityType::Function(0),
        );
    }

    let mut query = WasmFunction::new([]);
    // The option uses a tag at offset zero and an aligned resource handle at four.
    for fd in 0..streams.len() as u32 {
        memory::emit(
            &mut query,
            &[
                W::LocalGet(0),
                W::I32Const(fd as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Call(fd),
                W::I32Const(0),
                W::I32Load8U(mem(0, 0)),
                W::If(BlockType::Result(ValType::I32)),
                W::I32Const(0),
                W::I32Load(mem(4, 2)),
                W::Call(first_drop + u32::from(fd != 0)),
                W::I32Const(1),
                W::Else,
                W::I32Const(0),
                W::End,
                W::Return,
                W::End,
            ],
        );
    }
    memory::emit(&mut query, &[W::I32Const(0), W::End]);

    let mut functions = FunctionSection::new();
    functions.function(1);
    let mut code = CodeSection::new();
    code.function(&query);
    let mut exports = ExportSection::new();
    exports.export(QUERY, ExportKind::Func, imports.len());
    let mut module = Module::new();
    module.section(&types).section(&imports).section(&functions);
    memory::growable(&mut module, &mut exports);
    module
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

fn error(cause: impl std::fmt::Display) -> CompileError {
    CompileError::Input(format!(
        "unable to build the WASI terminal adapter: {cause}"
    ))
}
