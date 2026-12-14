//! Bound VarHandle accessors expose their precise MethodType. At the internal
//! dispatch boundary arguments and results are already boxed.
use super::super::var_handle::{self, modes};
use super::*;

const FIRST: i32 = array_factory::END;
pub(super) const UNSUPPORTED: i32 = FIRST + modes::NAMES.len() as i32;
pub(super) const END: i32 = UNSUPPORTED + 1;

pub(in crate::wasm::bytecode::language) fn create<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    linker.handle_features.variable = true;
    let handle = linker.builtin_instance(HANDLE);
    let mode = linker.classes.load_builtin(var_handle::MODE);
    let source = var_handle::HANDLE;
    nonnull(1, linker, code);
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
