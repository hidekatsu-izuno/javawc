//! Map interface defaults and AbstractMap's iterator-based string form.

use super::*;
use crate::wasm::bytecode::{
    concat,
    documents::{nonnull, virtual_call},
    exceptions::TAG,
};

const KEY: u32 = 1;
const TEXT: &str = "()Ljava/lang/String;";

pub(super) fn query<R: Read + Seek>(
    class: u32,
    op: Key,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let current = if op == Key::ReplaceMatch { 4 } else { 3 };
    code.extend([
        W::LocalGet(0),
        W::LocalGet(KEY),
        W::Call(virtual_method(class, Map, "get", GET, linker)?),
        W::LocalSet(current),
    ]);
    if op == Key::PutIfAbsent {
        code.extend([W::LocalGet(current), W::RefIsNull, W::If(BlockType::Empty)]);
        put(class, 2, linker, code)?;
        code.extend([W::Return, W::End, W::LocalGet(current)]);
        return Ok(vec![PAYLOAD]);
    }
    let conditional = matches!(op, Key::RemoveMatch | Key::ReplaceMatch);
    if conditional {
        code.extend([
            W::LocalGet(current),
            W::LocalGet(2),
            W::Call(objects_equal(class, linker)?),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    }
    present(class, current, linker, code)?;
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        if conditional {
            W::I32Const(0)
        } else if op == Key::Default {
            W::LocalGet(2)
        } else {
            W::RefNull(NULL_REF)
        },
        W::Return,
        W::End,
    ]);
    match op {
        Key::Default => code.push(W::LocalGet(current)),
        Key::Replace => put(class, 2, linker, code)?,
        Key::RemoveMatch => {
            remove(class, linker, code)?;
            code.push(W::I32Const(1));
        }
        Key::ReplaceMatch => {
            put(class, 3, linker, code)?;
            code.extend([W::Drop, W::I32Const(1)]);
        }
        _ => unreachable!("Map default accepting a key and value"),
    }
    Ok(vec![PAYLOAD])
}

pub(super) fn compute<R: Read + Seek>(
    class: u32,
    op: Compute,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let merge = op == Compute::Merge;
    let callback = if merge { 3 } else { 2 };
    let (current, result) = (callback + 1, callback + 2);
    nonnull(callback, linker, code);
    if merge {
        nonnull(2, linker, code);
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(KEY),
        W::Call(virtual_method(class, Map, "get", GET, linker)?),
        W::LocalSet(current),
    ]);
    if matches!(op, Compute::Absent | Compute::Present) {
        code.extend([W::LocalGet(current), W::RefIsNull]);
        if op == Compute::Absent {
            code.push(W::I32Eqz);
        }
        code.extend([
            W::If(BlockType::Empty),
            W::LocalGet(current),
            W::Return,
            W::End,
        ]);
    }
    if merge {
        code.extend([
            W::LocalGet(current),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(2),
            W::Else,
        ]);
    }
    code.push(W::LocalGet(callback));
    let (function, descriptor) = match op {
        Compute::Absent => {
            code.push(W::LocalGet(KEY));
            ("java/util/function/Function", GET)
        }
        Compute::Merge => {
            code.extend([W::LocalGet(current), W::LocalGet(2)]);
            ("java/util/function/BiFunction", PAIR)
        }
        _ => {
            code.extend([W::LocalGet(KEY), W::LocalGet(current)]);
            ("java/util/function/BiFunction", PAIR)
        }
    };
    code.push(W::Call(callback_call(
        class, function, "apply", descriptor, linker,
    )?));
    if merge {
        code.push(W::End);
    }
    code.extend([W::LocalTee(result), W::RefIsNull, W::If(BlockType::Empty)]);
    match op {
        Compute::Absent => {}
        Compute::Present | Compute::Merge => remove(class, linker, code)?,
        Compute::Always => {
            present(class, current, linker, code)?;
            code.push(W::If(BlockType::Empty));
            remove(class, linker, code)?;
            code.push(W::End);
        }
    }
    code.extend([W::Else]);
    put(class, result, linker, code)?;
    code.extend([W::Drop, W::End, W::LocalGet(result)]);
    Ok(vec![PAYLOAD; 2])
}

fn present<R: Read + Seek>(
    class: u32,
    current: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(current),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(0),
        W::LocalGet(KEY),
        W::Call(virtual_method(class, Map, "containsKey", HAS, linker)?),
        W::Else,
        W::I32Const(1),
        W::End,
    ]);
    Ok(())
}

fn put<R: Read + Seek>(
    class: u32,
    value: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(0),
        W::LocalGet(KEY),
        W::LocalGet(value),
        W::Call(virtual_method(class, Map, "put", PAIR, linker)?),
    ]);
    Ok(())
}

fn remove<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(0),
        W::LocalGet(KEY),
        W::Call(virtual_method(class, Map, "remove", GET, linker)?),
        W::Drop,
    ]);
    Ok(())
}

fn callback_call<R: Read + Seek>(
    class: u32,
    function: &str,
    method: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    Ok(linker
        .virtual_call(
            class,
            &MethodRef {
                class: function.into(),
                name: method.into(),
                descriptor: descriptor.into(),
            },
            true,
        )?
        .0)
}

pub(super) fn traverse<R: Read + Seek>(
    class: u32,
    replace: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITER: u32 = 2;
    const ENTRY: u32 = 3;
    const KEY: u32 = 4;
    const VALUE: u32 = 5;
    const EXCEPTION: u32 = 6;
    const MESSAGE: u32 = 7;
    nonnull(1, linker, code);
    let (has_next, next) = views::iter_entries(class, ITER, linker, code)?;
    let get_key = virtual_method(class, MapEntry, "getKey", NEXT, linker)?;
    let get_value = virtual_method(class, MapEntry, "getValue", NEXT, linker)?;
    let reads = [
        W::LocalGet(ENTRY),
        W::Call(get_key),
        W::LocalSet(KEY),
        W::LocalGet(ENTRY),
        W::Call(get_value),
        W::LocalSet(VALUE),
    ];
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITER),
        W::Call(next),
        W::LocalSet(ENTRY),
    ]);
    wrap_entry_state(reads, EXCEPTION, MESSAGE, linker, code)?;
    code.extend([W::LocalGet(1), W::LocalGet(KEY), W::LocalGet(VALUE)]);
    if replace {
        code.extend([
            W::Call(callback_call(
                class,
                "java/util/function/BiFunction",
                "apply",
                PAIR,
                linker,
            )?),
            W::LocalSet(VALUE),
        ]);
        let set_value = virtual_method(class, MapEntry, "setValue", GET, linker)?;
        wrap_entry_state(
            [
                W::LocalGet(ENTRY),
                W::LocalGet(VALUE),
                W::Call(set_value),
                W::Drop,
            ],
            EXCEPTION,
            MESSAGE,
            linker,
            code,
        )?;
    } else {
        code.push(W::Call(callback_call(
            class,
            "java/util/function/BiConsumer",
            "accept",
            "(Ljava/lang/Object;Ljava/lang/Object;)V",
            linker,
        )?));
    }
    code.extend([W::Br(0), W::End, W::End]);
    Ok(vec![PAYLOAD; 6])
}

fn wrap_entry_state<R: Read + Seek>(
    instructions: impl IntoIterator<Item = W<'static>>,
    error: u32,
    message: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let invalid = linker.exception(Builtin::IllegalStateException);
    let concurrent = linker.exception(Builtin::ConcurrentModificationException);
    let text = virtual_call(Builtin::Throwable, "toString", TEXT, linker)?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend(instructions);
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(error),
        W::RefTestNonNull(HeapType::Concrete(invalid)),
        W::If(BlockType::Empty),
        W::LocalGet(error),
        W::Call(text),
        W::LocalSet(message),
    ]);
    code.extend(exceptions::new_throwable(
        concurrent,
        W::LocalGet(error),
        W::LocalGet(message),
        true,
    ));
    code.extend([
        W::Throw(TAG),
        W::End,
        W::LocalGet(error),
        W::Throw(TAG),
        W::End,
    ]);
    Ok(())
}

pub(super) fn as_string<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITER: u32 = 1;
    const BUILDER: u32 = 2;
    const ENTRY: u32 = 3;
    const VALUE: u32 = 4;
    let (has_next, next) = views::iter_entries(class, ITER, linker, code)?;
    let builder_type = linker.builtin_instance(Builtin::StringBuilder);
    let constructor = MethodRef {
        class: Builtin::StringBuilder.name().into(),
        name: "<init>".into(),
        descriptor: "()V".into(),
    };
    let constructor = linker
        .construct(class, &constructor, builder_type, builder_type)?
        .expect("StringBuilder constructor");
    let get_key = virtual_method(class, MapEntry, "getKey", NEXT, linker)?;
    let get_value = virtual_method(class, MapEntry, "getValue", NEXT, linker)?;
    let append = virtual_call(
        Builtin::StringBuilder,
        "append",
        "(Ljava/lang/Object;)Ljava/lang/StringBuilder;",
        linker,
    )?;
    let finish = virtual_call(Builtin::StringBuilder, "toString", TEXT, linker)?;
    code.extend([
        W::LocalGet(ITER),
        W::Call(has_next),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(concat::word("{}", linker)),
        W::Return,
        W::End,
    ]);
    code.extend([
        W::StructNewDefault(builder_type),
        W::LocalTee(BUILDER),
        W::Call(constructor),
    ]);
    append_literal(BUILDER, "{", append, linker, code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(next),
        W::LocalSet(ENTRY),
    ]);
    for (separator, getter) in [(false, get_key), (true, get_value)] {
        if separator {
            append_literal(BUILDER, "=", append, linker, code);
        }
        code.extend([
            W::LocalGet(BUILDER),
            W::LocalGet(ENTRY),
            W::Call(getter),
            W::LocalTee(VALUE),
            W::LocalGet(0),
            W::RefEq,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(concat::word("(this Map)", linker)),
            W::Else,
            W::LocalGet(VALUE),
            W::End,
            W::Call(append),
            W::Drop,
        ]);
    }
    code.extend([W::LocalGet(ITER), W::Call(has_next), W::I32Eqz, W::BrIf(1)]);
    append_literal(BUILDER, ", ", append, linker, code);
    code.extend([W::Br(0), W::End, W::End]);
    append_literal(BUILDER, "}", append, linker, code);
    code.extend([W::LocalGet(BUILDER), W::Call(finish)]);
    Ok(vec![PAYLOAD; 4])
}

fn append_literal<R: Read + Seek>(
    builder: u32,
    text: &str,
    append: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(builder),
        W::Call(concat::word(text, linker)),
        W::Call(append),
        W::Drop,
    ]);
}
