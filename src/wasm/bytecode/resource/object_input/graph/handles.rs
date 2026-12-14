//! Shared wire handles, including descriptors and unshared-object markers.

use super::*;

const BASE_WIRE_HANDLE: i32 = 0x7e0000;
const OBJECT_ARRAY: &str = "[Ljava/lang/Object;";
const UNSHARED: Builtin = Builtin::Serialization(serialization::Class::UnsharedHandle);

pub(super) fn resolve<R: Read + Seek>(
    stream: u32,
    stream_hook: bool,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let (value, unshared, index, replacement) = (1, 2, 3, 4);
    let mut code = Vec::new();
    if stream_hook {
        field(stream, SUBSTITUTION_ENABLED, 0, &mut code);
        code.extend([
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(value),
            W::Return,
            W::End,
            W::LocalGet(0),
            W::LocalGet(value),
            W::Call(protected(stream, "resolveObject", SUBSTITUTE, linker)?),
        ]);
    } else {
        code.extend([
            W::LocalGet(value),
            W::Call(linker.serialization_hook(serialization::hooks::Kind::ReadResolve)),
        ]);
    }
    code.extend([
        W::LocalTee(replacement),
        W::LocalGet(value),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(value),
        W::Return,
        W::End,
    ]);
    if !stream_hook {
        code.extend([
            W::LocalGet(unshared),
            W::If(BlockType::Empty),
            W::LocalGet(replacement),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        if linker.classes.target_release() >= 15 {
            fail(
                Builtin::NullPointerException,
                "Cannot invoke \"Object.getClass()\" because \"rep\" is null",
                linker,
                &mut code,
            );
        } else {
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::NullPointerException),
            ));
        }
        code.extend([
            W::End,
            W::LocalGet(replacement),
            W::Call(linker.object_class_function()),
            W::Call(virtual_call(Builtin::Class, "isArray", "()Z", linker)?),
            W::If(BlockType::Empty),
            W::LocalGet(replacement),
            W::Call(linker.array_helper(crate::wasm::bytecode::arrays::Helper::Clone)),
            W::LocalSet(replacement),
            W::End,
            W::End,
        ]);
    }
    if linker.classes.target_release() >= 9 {
        use crate::wasm::bytecode::arrays::ARRAY_HEAP;
        // A replacement has its own type and, for arrays, length.
        field(stream, FILTER, 0, &mut code);
        code.extend([
            W::RefIsNull,
            W::LocalGet(replacement),
            W::RefIsNull,
            W::I32Or,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(replacement),
            W::Call(linker.object_class_function()),
            W::LocalGet(replacement),
            W::RefTestNonNull(ARRAY_HEAP),
            W::If(BlockType::Result(ValType::I32)),
            W::LocalGet(replacement),
            W::RefCastNonNull(ARRAY_HEAP),
            W::ArrayLen,
            W::Else,
            W::I32Const(-1),
            W::End,
            W::Call(linker.object_graph(Helper::Check)),
            W::End,
        ]);
    }
    replace(stream, index, replacement, linker, &mut code)?;
    code.extend([W::LocalGet(replacement), W::End]);
    Ok((
        Signature {
            params: vec![
                Value::Ref(stream),
                Value::Ref(OBJECT_TYPE),
                Value::Int,
                Value::Int,
            ],
            result: Some(Value::Ref(OBJECT_TYPE)),
        },
        Body::new([PAYLOAD], code),
    ))
}

pub(super) fn replace<R: Read + Seek>(
    stream: u32,
    index: u32,
    value: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load(OBJECT_ARRAY)?;
    field(stream, HANDLES, 0, code);
    code.extend([
        cast(array),
        W::LocalGet(index),
        W::LocalGet(value),
        W::ArraySet(array),
    ]);
    Ok(())
}

pub(super) fn read<R: Read + Seek>(
    stream: u32,
    index: u32,
    value: u32,
    unshared: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load(OBJECT_ARRAY)?;
    scalar(stream, 4, linker, code)?;
    code.extend([W::LocalTee(index), W::I32Const(BASE_WIRE_HANDLE), W::I32Sub]);
    field(stream, HANDLE_COUNT, 0, code);
    code.extend([W::I32GeU, W::If(BlockType::Empty)]);
    hex_error("invalid handle value: ", &[(index, 8)], value, linker, code)?;
    code.push(W::End);
    if let Some(unshared) = unshared {
        code.extend([W::LocalGet(unshared), W::If(BlockType::Empty)]);
        fail(
            INVALID_OBJECT,
            "cannot read back reference as unshared",
            linker,
            code,
        );
        code.push(W::End);
    }
    field(stream, HANDLES, 0, code);
    code.extend([
        cast(array),
        W::LocalGet(index),
        W::I32Const(BASE_WIRE_HANDLE),
        W::I32Sub,
        W::ArrayGet(array),
        W::LocalTee(value),
        W::RefTestNonNull(HeapType::Concrete(linker.builtin_instance(UNSHARED))),
        W::If(BlockType::Empty),
    ]);
    fail(
        INVALID_OBJECT,
        "cannot read back reference to unshared object",
        linker,
        code,
    );
    code.extend([W::End, W::LocalGet(value)]);
    Ok(())
}

pub(super) fn save<R: Read + Seek>(
    stream: u32,
    value: u32,
    unshared: Option<u32>,
    index: u32,
    store: u32,
    grown: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load(OBJECT_ARRAY)?;
    field(stream, HANDLE_COUNT, 0, code);
    code.push(W::LocalSet(index));
    field(stream, HANDLES, 0, code);
    code.extend([
        W::LocalTee(store),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(16),
        W::ArrayNewDefault(array),
        W::LocalSet(store),
        W::Else,
        W::LocalGet(store),
        cast(array),
        W::ArrayLen,
        W::LocalGet(index),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(index),
        W::I32Const(2),
        W::I32Mul,
        W::ArrayNewDefault(array),
        W::LocalTee(grown),
        cast(array),
        W::I32Const(0),
        W::LocalGet(store),
        cast(array),
        W::I32Const(0),
        W::LocalGet(index),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::LocalGet(grown),
        W::LocalSet(store),
        W::End,
        W::End,
    ]);
    put(stream, HANDLES, 0, [W::LocalGet(store)], code);
    code.extend([W::LocalGet(store), cast(array), W::LocalGet(index)]);
    if let Some(unshared) = unshared {
        code.extend([
            W::LocalGet(unshared),
            W::If(BlockType::Result(PAYLOAD)),
            W::StructNewDefault(linker.builtin_instance(UNSHARED)),
            W::Else,
            W::LocalGet(value),
            W::End,
        ]);
    } else {
        code.push(W::LocalGet(value));
    }
    code.push(W::ArraySet(array));
    put(
        stream,
        HANDLE_COUNT,
        0,
        [W::LocalGet(index), W::I32Const(1), W::I32Add],
        code,
    );
    Ok(())
}
