//! Access to the data attached to a hidden class mirror.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        Body, Signature, Value,
        boxing::{self, Primitive},
        classes::OBJECT,
        collections,
        exceptions::TAG,
    },
    dynamic_class::{HIDDEN_CLASS_DATA, MIRROR_CANONICAL_NAME, MIRROR_ID},
};

use super::{
    BUILTIN, Builtin, LOOKUP_CLASS, Linker, MODES, NULL_REF, ORIGINAL, PAYLOAD, concat,
    deny_lookup, exceptions, field, nonnull, virtual_call,
};

const TYPE: u32 = 2;

pub(super) fn emit<R: Read + Seek>(
    indexed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let data = if indexed { 4 } else { 3 };
    let key = data + 1;
    let lookup = linker.builtin_instance(BUILTIN);
    let class = linker.builtin_instance(Builtin::Class);
    let storage = linker.classes.load("[Ljava/lang/Object;")?;
    let cast = virtual_call(
        Builtin::Class,
        "cast",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;

    nonnull(0, linker, code);
    if !indexed {
        nonnull(TYPE, linker, code);
    }
    code.extend([
        W::Call(concat::word("_", linker)),
        W::LocalGet(1),
        W::Call(linker.string_equals()),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(concat::word("name must be \"_\": ", linker)),
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("null", linker)),
        W::Else,
        W::LocalGet(1),
        W::End,
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(data),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(data),
        code,
    );
    code.push(W::End);
    field(lookup, MODES, 0, code);
    code.extend([
        W::I32Const(ORIGINAL),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    deny_lookup(" does not have ORIGINAL access", data, linker, code)?;
    code.push(W::End);

    field(lookup, LOOKUP_CLASS, 0, code);
    code.extend([W::LocalTee(data), W::Call(linker.initialize_mirror())]);
    if indexed {
        field(class, MIRROR_ID, data, code);
        code.push(W::LocalSet(key));
    }
    field(class, MIRROR_CANONICAL_NAME, data, code);
    code.extend([
        W::LocalTee(data),
        W::RefTestNonNull(HeapType::Concrete(storage)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(data),
        W::RefCastNonNull(HeapType::Concrete(storage)),
        W::I32Const(HIDDEN_CLASS_DATA as i32),
        W::ArrayGet(storage),
        W::LocalSet(data),
    ]);
    if indexed {
        code.extend([
            W::LocalGet(key),
            W::LocalGet(data),
            W::LocalGet(3),
            W::Call(linker.import(Import::ReadHiddenClassDataElement)),
            W::LocalSet(data),
        ]);
        nonnull(TYPE, linker, code);
    }

    field(class, MIRROR_ID, TYPE, code);
    code.push(W::LocalSet(key));
    for target in Primitive::VALUES {
        code.extend([
            W::LocalGet(key),
            W::I32Const(target.mirror_id()),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        widen(data, target, cast, linker, code);
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(key),
        W::I32Const(Primitive::Void.mirror_id()),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    let message = concat::word("parameter type cannot be void", linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(message),
        code,
    );
    code.extend([W::End, W::LocalGet(TYPE), W::LocalGet(data), W::Call(cast)]);
    Ok(vec![PAYLOAD, ValType::I32])
}

fn widen<R: Read + Seek>(
    data: u32,
    target: Primitive,
    cast: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    nonnull(data, linker, code);
    for source in Primitive::VALUES
        .into_iter()
        .filter(|source| source.widens_to(target))
    {
        let wrapper = linker.builtin_instance(Builtin::Wrapper(source));
        code.extend([
            W::LocalGet(data),
            W::RefTestNonNull(HeapType::Concrete(wrapper)),
            W::If(BlockType::Empty),
        ]);
        if source == target {
            code.push(W::LocalGet(data));
        } else {
            code.extend(boxing::load_value(wrapper, data));
            source.convert(target, code);
            code.push(W::Call(linker.wrapper_factory(target)));
        }
        code.extend([W::Return, W::End]);
    }
    let wrapper = linker.builtin_instance(Builtin::Wrapper(target));
    code.extend([
        W::Call(linker.class_mirror(wrapper).1),
        W::LocalGet(data),
        W::Call(cast),
        W::Return,
    ]);
}

// List dispatch happens where the data was supplied. Its concrete Wasm type
// may belong to that instance even if a different one is running the bootstrap.
pub(in crate::wasm::bytecode) fn read_element<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const RESULT: u32 = 2;
    let cast = virtual_call(
        Builtin::Class,
        "cast",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;
    let list = Builtin::Collections(collections::Class::List);
    let get = virtual_call(list, "get", "(I)Ljava/lang/Object;", linker)?;
    let list = linker.classes.load_builtin(list);
    let mut code = vec![W::Block(BlockType::Empty)];
    exceptions::open_catch(&mut code);
    code.extend([
        W::Call(linker.class_mirror(list).1),
        W::LocalGet(0),
        W::Call(cast),
        W::LocalGet(1),
        W::Call(get),
        W::LocalSet(RESULT),
        W::Br(2),
    ]);
    exceptions::close_catch(&mut code);
    let runtime = linker.builtin_instance(Builtin::RuntimeException);
    let error = linker.builtin_instance(Builtin::Error);
    code.extend([
        W::LocalTee(RESULT),
        W::RefTestNonNull(HeapType::Concrete(runtime)),
        W::LocalGet(RESULT),
        W::RefTestNonNull(HeapType::Concrete(error)),
        W::I32Or,
        W::If(BlockType::Empty),
        W::LocalGet(RESULT),
        W::Throw(TAG),
        W::End,
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::InternalError),
        W::LocalGet(RESULT),
        W::RefNull(NULL_REF),
        true,
    ));
    code.extend([W::Throw(TAG), W::End, W::LocalGet(RESULT), W::End]);
    Ok((
        Signature {
            params: vec![Value::Ref(OBJECT), Value::Int],
            result: Some(Value::Ref(OBJECT)),
        },
        Body::new([PAYLOAD], code),
    ))
}
