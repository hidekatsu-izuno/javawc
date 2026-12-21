//! Bound VarHandle accessors expose their precise MethodType. At the internal
//! dispatch boundary arguments and results are already boxed.
use super::super::var_handle::{self, modes};
use super::*;

const FIRST: i32 = array_factory::END;
pub(in crate::wasm::bytecode::language) const UNSUPPORTED: i32 = FIRST + modes::NAMES.len() as i32;
const CHECKED_FILTER: i32 = UNSUPPORTED + 1;
pub(super) const END: i32 = CHECKED_FILTER + 1;

pub(in crate::wasm::bytecode::language) fn create<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    linker.handle_features.variable = true;
    let handle = linker.builtin_instance(HANDLE);
    let mode = linker.classes.load_builtin(var_handle::MODE);
    let source = var_handle::HANDLE;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(virtual_call(
            source,
            "accessModeType",
            "(Ljava/lang/invoke/VarHandle$AccessMode;)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(virtual_call(
            source,
            "isAccessModeSupported",
            "(Ljava/lang/invoke/VarHandle$AccessMode;)Z",
            linker,
        )?),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(0),
    ]);
    // Unsupported modes retain the mode object and fail at invocation.
    // Exactness is checked against the public MethodType. The boxed call
    // below needs the adapting view of the same underlying storage.
    if linker.classes.target_release() >= 16 {
        code.push(W::Call(virtual_call(
            source,
            "withInvokeBehavior",
            "()Ljava/lang/invoke/VarHandle;",
            linker,
        )?));
    }
    code.extend([
        W::Else,
        W::LocalGet(1),
        W::End,
        W::LocalTee(0),
        W::LocalGet(0),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(mode)),
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(UNSUPPORTED),
        W::Else,
    ]);
    field(mode, 1, 1, code);
    code.extend([
        W::I32Const(FIRST),
        W::I32Add,
        W::End,
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(handle),
    ]);
    Ok(())
}

pub(super) fn dispatch<R: Read + Seek>(
    class: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const ID: u32 = 4;
    if linker.classes.target_release() >= 22 {
        dispatch_filter(class, linker, code);
    }
    field(class, KIND, 0, code);
    code.extend([
        W::I32Const(FIRST),
        W::I32Sub,
        W::LocalTee(ID),
        W::I32Const(UNSUPPORTED - FIRST),
        W::I32LeU,
        W::If(BlockType::Empty),
    ]);
    field(class, TARGET, 0, code);
    code.extend([
        W::LocalSet(3),
        W::LocalGet(ID),
        W::I32Const(UNSUPPORTED - FIRST),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    unsupported(3, linker, code)?;
    code.push(W::End);
    if linker.classes.target_release() >= 22 {
        super::super::super::foreign::variable::dispatch(3, ID, linker, code)?;
    }
    // The cooperative store preserves program order. Keep ordered view
    // accesses distinct from plain accesses for alignment checks.
    let mut operations = std::collections::BTreeMap::new();
    for (id, &(name, _, group)) in modes::ACCESS.iter().enumerate() {
        use modes::Group::*;
        let operation = match group {
            Load if name != "get" => "getVolatile",
            Write if name != "set" => "setVolatile",
            Compare => "compareAndSet",
            Exchange => "compareAndExchange",
            Set => "getAndSet",
            Add => "getAndAdd",
            Bits => name.trim_end_matches("Acquire").trim_end_matches("Release"),
            _ => name,
        };
        let operands = match group {
            Load => 0,
            Compare | Exchange => 2,
            _ => 1,
        };
        *operations.entry((operation, operands)).or_insert(0i32) |= 1 << id;
    }
    code.extend([
        W::I32Const(1),
        W::LocalGet(ID),
        W::I32Shl,
        W::LocalSet(ID),
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::End,
        W::LocalSet(5),
    ]);
    for ((name, operands), mask) in operations {
        code.extend([
            W::LocalGet(ID),
            W::I32Const(mask),
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        for count in operands..=operands + 2 {
            code.extend([
                W::LocalGet(5),
                W::I32Const(count),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(3),
            ]);
            for index in 0..count {
                code.extend([
                    W::LocalGet(1),
                    cast(array),
                    W::I32Const(index),
                    W::ArrayGet(array),
                ]);
            }
            let descriptor = format!(
                "({})Ljava/lang/Object;",
                "Ljava/lang/Object;".repeat(count as usize)
            );
            code.extend([
                W::Call(virtual_call(var_handle::HANDLE, name, &descriptor, linker)?),
                W::Return,
                W::End,
            ]);
        }
        code.push(W::End);
    }
    throw(WRONG, linker, code);
    code.push(W::End);
    Ok(())
}

pub(super) fn unsupported<R: Read + Seek>(
    mode: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if linker.classes.target_release() >= 25 {
        let name = virtual_call(
            var_handle::MODE,
            "methodName",
            "()Ljava/lang/String;",
            linker,
        )?;
        code.extend([W::LocalGet(mode), W::Call(name), W::LocalSet(mode)]);
        crate::wasm::bytecode::exceptions::throw_new_with_message(
            linker.exception(Builtin::UnsupportedOperationException),
            W::LocalGet(mode),
            code,
        );
    } else {
        throw(Builtin::UnsupportedOperationException, linker, code);
    }
    Ok(())
}

/// A direct executable declares its exception types in the class file. For
/// composed handles only the exception thrown by the filter itself is known.
pub(in crate::wasm::bytecode::language) fn check_filter<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TAG_ID: u32 = 1;
    const MEMBER: u32 = 2;
    const THROWS: u32 = 3;
    const INDEX: u32 = 4;
    const EXCEPTION: u32 = 5;
    let handle = linker.builtin_instance(HANDLE);
    let classes = linker.classes.load("[Ljava/lang/Class;")?;
    let assignable = virtual_call(
        Builtin::Class,
        "isAssignableFrom",
        "(Ljava/lang/Class;)Z",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            HANDLE,
            "asFixedArity",
            "()Ljava/lang/invoke/MethodHandle;",
            linker,
        )?),
        W::LocalSet(0),
    ]);
    is_direct_method(handle, 0, linker, code);
    code.push(W::If(BlockType::Empty));
    unreflect::exact_mirror(0, TAG_ID, MEMBER, linker, code)?;
    code.extend([
        W::LocalGet(MEMBER),
        W::Call(virtual_call(
            Builtin::Executable,
            "getExceptionTypes",
            "()[Ljava/lang/Class;",
            linker,
        )?),
        W::LocalSet(THROWS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(THROWS),
        cast(classes),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(THROWS),
        cast(classes),
        W::LocalGet(INDEX),
        W::ArrayGet(classes),
        W::LocalSet(EXCEPTION),
    ]);
    for class in [Builtin::RuntimeException, Builtin::Error] {
        let ty = linker.classes.load_builtin(class);
        code.extend([
            W::Call(linker.class_mirror(ty).1),
            W::LocalGet(EXCEPTION),
            W::Call(assignable),
        ]);
    }
    code.extend([W::I32Or, W::I32Eqz, W::If(BlockType::Empty)]);
    crate::wasm::bytecode::exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(concat::word(
            "Cannot adapt a var handle with a method handle which throws checked exceptions",
            linker,
        )),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    // Guard the filter, leaving errors raised by the storage operation alone.
    field(handle, TYPE, 0, code);
    code.extend([
        W::LocalGet(0),
        W::I32Const(CHECKED_FILTER),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(handle),
    ]);
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD])
}

fn dispatch_filter<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    use crate::wasm::bytecode::exceptions;
    const ERROR: u32 = 3;
    field(class, KIND, 0, code);
    code.extend([
        W::I32Const(CHECKED_FILTER),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    field(class, TARGET, 0, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(linker.handle_dispatch()),
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(ERROR));
    for exception in [Builtin::RuntimeException, Builtin::Error] {
        let ty = linker.classes.load_builtin(exception);
        code.push(W::LocalGet(ERROR));
        linker.type_test(ty, code);
        code.extend([
            W::If(BlockType::Empty),
            W::LocalGet(ERROR),
            W::Throw(exceptions::TAG),
            W::End,
        ]);
    }
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IllegalStateException),
        W::LocalGet(ERROR),
        W::Call(concat::word(
            "Adapter handle threw checked exception",
            linker,
        )),
        true,
    ));
    code.extend([W::Throw(exceptions::TAG), W::End]);
}
