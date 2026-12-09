//! WASI clocks for java.lang.System and monitor waits.

use wasm_encoder::{
    BlockType, CodeSection, ComponentBuilder, ComponentTypeRef, CustomSection, EntityType,
    ExportKind, ExportSection, Function, FunctionSection, GlobalSection, ImportSection,
    Instruction as W, MemArg, MemorySection, MemoryType, Module, PrimitiveValType, TypeSection,
    ValType,
};
use wit_parser::Resolve;

use super::{CompileError, Result};

// Keep the interface used by shared-core artifacts that only use monitor waits.
pub(super) const MODULE: &str = "javawc:runtime/wait";
const MONOTONIC: &str = "wasi:clocks/monotonic-clock@0.2.0";
const WALL: &str = "wasi:clocks/wall-clock@0.2.0";
const POLL: &str = "wasi:io/poll@0.2.0";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Operation {
    Wait,
    WallMillis,
    MonotonicNanos,
    NanoAdjustment,
    ProcessStartMillis,
}

impl Operation {
    pub const ALL: [Self; 5] = [
        Self::Wait,
        Self::WallMillis,
        Self::MonotonicNanos,
        Self::NanoAdjustment,
        Self::ProcessStartMillis,
    ];

    pub fn core_name(self) -> &'static str {
        match self {
            Self::Wait => "wait-nanos",
            Self::WallMillis => "wall-millis",
            Self::MonotonicNanos => "monotonic-nanos",
            Self::NanoAdjustment => "nano-adjustment",
            Self::ProcessStartMillis => "process-start-millis",
        }
    }

    fn component_name(self) -> &'static str {
        match self {
            Self::Wait => "javawc-runtime-wait-nanos",
            Self::WallMillis => "javawc-runtime-wall-millis",
            Self::MonotonicNanos => "javawc-runtime-monotonic-nanos",
            Self::NanoAdjustment => "javawc-runtime-nano-adjustment",
            Self::ProcessStartMillis => "javawc-runtime-process-start-millis",
        }
    }

    fn uses_wall(self) -> bool {
        matches!(
            self,
            Self::WallMillis | Self::NanoAdjustment | Self::ProcessStartMillis
        )
    }

    fn signature(self) -> (&'static [ValType], &'static [ValType]) {
        match self {
            Self::Wait => (&[ValType::I64], &[]),
            Self::WallMillis | Self::MonotonicNanos | Self::ProcessStartMillis => {
                (&[], &[ValType::I64])
            }
            Self::NanoAdjustment => (&[ValType::I64], &[ValType::I64]),
        }
    }
}

fn mem(offset: u64, align: u32) -> MemArg {
    MemArg {
        offset,
        align,
        target: wasm_encoder::MemArgTarget::Memory(0),
        ordering: None,
    }
}

pub(super) fn component_import(builder: &mut ComponentBuilder, op: Operation) -> u32 {
    let (ty, mut encoder) = builder.type_function(None);
    let (params, result) = op.signature();
    super::component::encode_signature(
        &mut encoder,
        &[PrimitiveValType::S64][..params.len()],
        result.first().map(|_| PrimitiveValType::S64),
    );
    let function = builder.import(op.component_name(), ComponentTypeRef::Func(ty));
    builder.lower_func(None, function, [])
}

pub(super) fn link(app: Vec<u8>, operations: impl Iterator<Item = Operation>) -> Result<Vec<u8>> {
    let operations: Vec<_> = operations.collect();
    if operations.is_empty() {
        return Ok(app);
    }
    super::component::link_adapter(
        app,
        "javawc-time",
        adapter(&operations)?,
        operations.into_iter().map(Operation::component_name),
    )
}

fn adapter(operations: &[Operation]) -> Result<Vec<u8>> {
    let mut resolve = Resolve::default();
    resolve
        .push_str("io.wit", include_str!("http/io.wit"))
        .map_err(error)?;
    resolve
        .push_str("clock.wit", include_str!("http/clock.wit"))
        .map_err(error)?;
    let mut world = "package javawc:runtime; world time-host {\n".to_owned();
    if operations.contains(&Operation::Wait) || operations.contains(&Operation::MonotonicNanos) {
        world.push_str("import wasi:clocks/monotonic-clock@0.2.0;\n");
    }
    if operations.contains(&Operation::Wait) {
        world.push_str("import wasi:io/poll@0.2.0;\n");
    }
    let needs_wall = operations.iter().any(|op| op.uses_wall());
    let tracks_process = operations.contains(&Operation::ProcessStartMillis);
    if needs_wall {
        world.push_str("import wasi:clocks/wall-clock@0.2.0;\n");
    }

    let mut types = TypeSection::new();
    let mut imports = ImportSection::new();
    let mut functions = FunctionSection::new();
    let mut code = CodeSection::new();
    let mut wall_clock = None;
    for &op in operations {
        let body = {
            let mut add_import = |module, name, args: &[ValType], result: &[ValType]| {
                let index = imports.len();
                let ty = types.len();
                types
                    .ty()
                    .function(args.iter().copied(), result.iter().copied());
                imports.import(module, name, EntityType::Function(ty));
                index
            };
            match op {
                Operation::Wait => {
                    let subscribe = add_import(
                        MONOTONIC,
                        "subscribe-duration",
                        &[ValType::I64],
                        &[ValType::I32],
                    );
                    let wait = add_import(POLL, "[method]pollable.block", &[ValType::I32], &[]);
                    let drop = add_import(POLL, "[resource-drop]pollable", &[ValType::I32], &[]);
                    function(
                        [ValType::I32],
                        [
                            W::LocalGet(0),
                            W::Call(subscribe),
                            W::LocalTee(1),
                            W::Call(wait),
                            W::LocalGet(1),
                            W::Call(drop),
                            W::End,
                        ],
                    )
                }
                Operation::WallMillis => {
                    let now = *wall_clock
                        .get_or_insert_with(|| add_import(WALL, "now", &[ValType::I32], &[]));
                    function([], wall_millis(now))
                }
                Operation::MonotonicNanos => {
                    let now = add_import(MONOTONIC, "now", &[], &[ValType::I64]);
                    function([], [W::Call(now), W::End])
                }
                Operation::NanoAdjustment => {
                    let now = *wall_clock
                        .get_or_insert_with(|| add_import(WALL, "now", &[ValType::I32], &[]));
                    let mut adjustment = vec![W::I32Const(0), W::Call(now)];
                    nano_adjustment(wall_seconds(), wall_nanos(), &mut adjustment);
                    adjustment.push(W::End);
                    function([ValType::I64], adjustment)
                }
                Operation::ProcessStartMillis => {
                    let now = *wall_clock
                        .get_or_insert_with(|| add_import(WALL, "now", &[ValType::I32], &[]));
                    let mut startup = Vec::new();
                    super::process_handle::cache_timestamp(
                        0,
                        |code| code.extend(wall_millis_value(now)),
                        &mut startup,
                    );
                    startup.push(W::End);
                    function([], startup)
                }
            }
        };
        functions.function(types.len());
        world.push_str("export ");
        world.push_str(op.component_name());
        world.push_str(match op {
            Operation::Wait => ": func(arg0: s64);\n",
            Operation::WallMillis | Operation::MonotonicNanos | Operation::ProcessStartMillis => {
                ": func() -> s64;\n"
            }
            Operation::NanoAdjustment => ": func(arg0: s64) -> s64;\n",
        });
        let (params, result) = op.signature();
        types
            .ty()
            .function(params.iter().copied(), result.iter().copied());
        code.function(&body);
    }
    world.push('}');
    let package = resolve.push_str("time.wit", &world).map_err(error)?;
    let world = resolve
        .select_world(&[package], Some("time-host"))
        .map_err(error)?;
    let metadata = wit_component::metadata::encode(
        &resolve,
        world,
        wit_component::StringEncoding::UTF8,
        None,
        false,
    )
    .map_err(error)?;

    let mut exports = ExportSection::new();
    for (index, op) in operations.iter().enumerate() {
        exports.export(
            op.component_name(),
            ExportKind::Func,
            imports.len() + index as u32,
        );
    }
    let mut module = Module::new();
    module.section(&types).section(&imports).section(&functions);
    if needs_wall {
        core_memory(&mut module, &mut exports);
    }
    if tracks_process {
        let mut globals = GlobalSection::new();
        super::process_handle::time_global(&mut globals);
        module.section(&globals);
    }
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

fn wall_seconds() -> [W<'static>; 2] {
    [W::I32Const(0), W::I64Load(mem(0, 3))]
}

fn wall_nanos() -> [W<'static>; 3] {
    [W::I32Const(0), W::I32Load(mem(8, 2)), W::I64ExtendI32U]
}

fn wall_millis_value(now: u32) -> impl Iterator<Item = W<'static>> {
    [W::I32Const(0), W::Call(now)]
        .into_iter()
        .chain(wall_seconds())
        .chain([W::I64Const(1000), W::I64Mul])
        .chain(wall_nanos())
        .chain([W::I64Const(1_000_000), W::I64DivU, W::I64Add])
}

fn nano_adjustment(
    seconds: impl IntoIterator<Item = W<'static>>,
    nanos: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    // Offsets outside the OpenJDK window cause the caller to refresh its offset.
    const LIMIT: i64 = 1 << 32;
    code.extend(seconds);
    code.extend([
        W::LocalGet(0),
        W::I64Sub,
        W::LocalTee(1),
        W::I64Const(LIMIT),
        W::I64GeS,
        W::LocalGet(1),
        W::I64Const(-LIMIT),
        W::I64LeS,
        W::I32Or,
        W::If(BlockType::Result(ValType::I64)),
        W::I64Const(-1),
        W::Else,
        W::LocalGet(1),
        W::I64Const(1_000_000_000),
        W::I64Mul,
    ]);
    code.extend(nanos);
    code.extend([W::I64Add, W::End]);
}

fn function(
    locals: impl IntoIterator<Item = ValType>,
    code: impl IntoIterator<Item = W<'static>>,
) -> Function {
    let mut function = Function::new_with_locals_types(locals);
    for instruction in code {
        function.instruction(&instruction);
    }
    function
}

fn error(cause: impl std::fmt::Display) -> CompileError {
    CompileError::Input(format!("unable to link the WASI time functions: {cause:#}"))
}

pub(super) fn core_memory(module: &mut Module, exports: &mut ExportSection) {
    let mut memory = MemorySection::new();
    memory.memory(MemoryType {
        minimum: 1,
        maximum: Some(1),
        memory64: false,
        shared: false,
        page_size_log2: None,
    });
    module.section(&memory);
    exports.export("memory", ExportKind::Memory, 0);
}

pub(super) fn wall_millis(now: u32) -> impl Iterator<Item = W<'static>> {
    wall_millis_value(now).chain([W::End])
}
