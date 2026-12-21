//! Clear a registry's handlers and explicit logging levels.

use super::*;

const LOGGER_LOCAL: u32 = 2;
const HANDLERS_LOCAL: u32 = 3;
const HANDLER_LOCAL: u32 = 4;
const THROWN: u32 = 5;
const INDEX: u32 = 6;

pub(in crate::wasm::bytecode::logging::jul) fn registered<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<[ValType; 5]> {
    let logger = linker.classes.load_builtin(LOGGER);
    let registry = linker.logging_registry();
    let array = linker.classes.load(HANDLERS_ARRAY)?;
    let remove = virtual_call(
        LOGGER,
        "removeHandler",
        "(Ljava/util/logging/Handler;)V",
        linker,
    )?;
    let close = virtual_call(HANDLER, "close", "()V", linker)?;
    let set_level = virtual_call(LOGGER, "setLevel", PUT_LEVEL, linker)?;
    let exception = linker.classes.load_builtin(Builtin::Exception);

    code.extend([
        W::Call(linker.initialize(logger)),
        W::GlobalGet(registry.head),
        W::LocalSet(LOGGER_LOCAL),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(LOGGER_LOCAL),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    field(logger, HANDLERS, LOGGER_LOCAL, code);
    code.extend([
        W::LocalTee(HANDLERS_LOCAL),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(HANDLERS_LOCAL),
        array_cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(LOGGER_LOCAL),
        W::LocalGet(HANDLERS_LOCAL),
        array_cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalTee(HANDLER_LOCAL),
        W::Call(remove),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([W::LocalGet(HANDLER_LOCAL), W::Call(close), W::Br(2)]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(THROWN),
        W::RefTestNonNull(HeapType::Concrete(exception)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(THROWN),
        W::Throw(exceptions::TAG),
        W::End,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::LocalGet(LOGGER_LOCAL),
        W::LocalGet(LOGGER_LOCAL),
        W::GlobalGet(registry.root),
        W::RefEq,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    level_constant("INFO", linker, code);
    code.extend([W::Else, W::RefNull(NULL_REF), W::End, W::Call(set_level)]);
    // The next access to the root will use the replacement configuration.
    put(logger, LOGGER_LOCAL, HANDLERS, [W::RefNull(NULL_REF)], code);
    field(logger, NEXT, LOGGER_LOCAL, code);
    code.extend([W::LocalSet(LOGGER_LOCAL), W::Br(0), W::End, W::End]);
    Ok([PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}
