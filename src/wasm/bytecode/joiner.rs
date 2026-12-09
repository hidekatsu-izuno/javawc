//! StringJoiner operations over guest strings and the mutable UTF-16 builder.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::MethodRef;

use super::{
    Body, concat,
    documents::{field, nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD, TAG},
    language,
    link::{CONSTRUCTOR, Linker, NULL_REF},
};

pub(super) const FIELDS: &[ValType] = &[PAYLOAD; 5];
const DELIMITER: u32 = 0;
const PREFIX: u32 = 1;
const SUFFIX: u32 = 2;
const EMPTY_VALUE: u32 = 3;
const CONTENT: u32 = 4;

const INIT: &str = "(Ljava/lang/CharSequence;)V";
const DECORATED: &str =
    "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;Ljava/lang/CharSequence;)V";
const TEXT: &str = "()Ljava/lang/String;";
const BUILDER_TEXT: &str = "(Ljava/lang/String;)Ljava/lang/StringBuilder;";
pub(super) const BUILDER_SEQUENCE: &str = "(Ljava/lang/CharSequence;)Ljava/lang/StringBuilder;";
pub(super) const ADD: &str = "(Ljava/lang/CharSequence;)Ljava/util/StringJoiner;";
pub(super) const MERGE: &str = "(Ljava/util/StringJoiner;)Ljava/util/StringJoiner;";

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init(bool),
    SetEmptyValue,
    Add,
    Merge,
    Length,
    ToString,
}

impl Method {
    const OPERATIONS: &[(&str, &str, Self)] = &[
        (CONSTRUCTOR, INIT, Self::Init(false)),
        (CONSTRUCTOR, DECORATED, Self::Init(true)),
        ("setEmptyValue", ADD, Self::SetEmptyValue),
        ("add", ADD, Self::Add),
        ("merge", MERGE, Self::Merge),
        ("length", "()I", Self::Length),
        ("toString", TEXT, Self::ToString),
    ];

    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::OPERATIONS
            .iter()
            .find_map(|&(n, d, method)| ((n, d) == (name, descriptor)).then_some(method))
    }

    pub fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::OPERATIONS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let legacy = linker.classes.target_release() == 8;
        let locals = match self {
            Self::Init(decorated) => {
                let stringify = linker.object_to_string()?;
                if decorated {
                    for (local, text) in [
                        (2, "The prefix must not be null"),
                        (1, "The delimiter must not be null"),
                        (3, "The suffix must not be null"),
                    ] {
                        nonnull_message(local, text, linker, &mut code);
                    }
                    for (local, slot) in [(2, PREFIX), (1, DELIMITER), (3, SUFFIX)] {
                        write(
                            class,
                            0,
                            slot,
                            [W::LocalGet(local), W::Call(stringify)],
                            &mut code,
                        );
                    }
                } else {
                    nonnull_message(1, "The delimiter must not be null", linker, &mut code);
                    let empty = concat::word("", linker);
                    write(
                        class,
                        0,
                        DELIMITER,
                        [W::LocalGet(1), W::Call(stringify)],
                        &mut code,
                    );
                    write(class, 0, PREFIX, [W::Call(empty)], &mut code);
                    write(class, 0, SUFFIX, [W::Call(empty)], &mut code);
                }
                if legacy {
                    receiver(class, 0, &mut code);
                    field(class, PREFIX, 0, &mut code);
                    field(class, SUFFIX, 0, &mut code);
                    code.extend([
                        W::Call(linker.concatenate_strings(2)),
                        set(class, EMPTY_VALUE),
                    ]);
                } else if linker.classes.target_release() >= 17 {
                    let length = virtual_call(Builtin::String, "length", "()I", linker)?;
                    add_affixes(class, length, W::I64Const(0), &mut code);
                    check_length(if decorated { 4 } else { 2 }, linker, &mut code);
                    code.push(W::Drop);
                    code.push(W::End);
                    return Ok(Body::new([ValType::I64], code));
                }
                Vec::new()
            }
            Self::SetEmptyValue => {
                nonnull_message(1, "The empty value must not be null", linker, &mut code);
                write(
                    class,
                    0,
                    EMPTY_VALUE,
                    [W::LocalGet(1), W::Call(linker.object_to_string()?)],
                    &mut code,
                );
                code.push(W::LocalGet(0));
                Vec::new()
            }
            Self::Add => {
                if !legacy {
                    concat::object_string(1, linker, &mut code)?;
                    code.push(W::LocalSet(1));
                    nonnull(1, linker, &mut code);
                }
                prepare_body(class, linker, &mut code)?;
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::StringBuilder,
                        "append",
                        if legacy {
                            BUILDER_SEQUENCE
                        } else {
                            BUILDER_TEXT
                        },
                        linker,
                    )?),
                    W::Drop,
                    W::LocalGet(0),
                ]);
                vec![PAYLOAD]
            }
            Self::Merge => {
                nonnull(1, linker, &mut code);
                field(class, CONTENT, 1, &mut code);
                code.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Return,
                    W::End,
                ]);
                let to_string = virtual_call(Builtin::StringBuilder, "toString", TEXT, linker)?;
                let add = virtual_call(Builtin::StringJoiner, "add", ADD, linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(2),
                    W::Call(to_string),
                    W::Call(add),
                ]);
                vec![PAYLOAD]
            }
            Self::Length => {
                let string_length = virtual_call(Builtin::String, "length", "()I", linker)?;
                let builder_length = virtual_call(Builtin::StringBuilder, "length", "()I", linker)?;
                field(class, CONTENT, 0, &mut code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I64)),
                ]);
                empty_value(class, 2, legacy, Some(string_length), &mut code);
                code.extend([
                    W::I64Const(0),
                    W::Else,
                    W::LocalGet(1),
                    W::Call(builder_length),
                    W::I64ExtendI32U,
                    W::End,
                    W::LocalSet(3),
                ]);
                add_affixes(class, string_length, W::LocalGet(3), &mut code);
                check_length(3, linker, &mut code);
                vec![PAYLOAD, PAYLOAD, ValType::I64]
            }
            Self::ToString => {
                let stringify = virtual_call(Builtin::StringBuilder, "toString", TEXT, linker)?;
                field(class, CONTENT, 0, &mut code);
                code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
                empty_value(class, 2, legacy, None, &mut code);
                field(class, PREFIX, 0, &mut code);
                field(class, SUFFIX, 0, &mut code);
                code.extend([W::Call(linker.concatenate_strings(2)), W::Return, W::End]);
                field(class, PREFIX, 0, &mut code);
                code.extend([W::LocalGet(1), W::Call(stringify)]);
                field(class, SUFFIX, 0, &mut code);
                code.push(W::Call(linker.concatenate_strings(3)));
                vec![PAYLOAD, PAYLOAD]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn empty_value(
    class: u32,
    local: u32,
    legacy: bool,
    length: Option<u32>,
    code: &mut Vec<W<'static>>,
) {
    field(class, EMPTY_VALUE, 0, code);
    if !legacy {
        code.extend([
            W::LocalTee(local),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(local),
        ]);
    }
    if let Some(length) = length {
        code.push(W::Call(length));
    }
    code.push(W::Return);
    if !legacy {
        code.push(W::End);
    }
}

fn add_affixes(class: u32, length: u32, content_length: W<'static>, code: &mut Vec<W<'static>>) {
    code.push(content_length);
    for slot in [PREFIX, SUFFIX] {
        field(class, slot, 0, code);
        code.extend([W::Call(length), W::I64ExtendI32U, W::I64Add]);
    }
}

fn check_length<R: Read + Seek>(length: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalTee(length),
        W::I64Const(i64::from(i32::MAX)),
        W::I64GtU,
        W::If(BlockType::Empty),
    ]);
    let error = linker.exception(Builtin::OutOfMemoryError);
    let message = concat::word("Requested array size exceeds VM limit", linker);
    code.extend(exceptions::new_throwable(
        error,
        W::RefNull(NULL_REF),
        W::Call(message),
        true,
    ));
    code.extend([W::Throw(TAG), W::End, W::LocalGet(length), W::I32WrapI64]);
}

fn nonnull_message<R: Read + Seek>(
    local: u32,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    let error = linker.exception(Builtin::NullPointerException);
    let message = concat::word(message, linker);
    code.extend(exceptions::new_throwable(
        error,
        W::RefNull(NULL_REF),
        W::Call(message),
        true,
    ));
    code.extend([W::Throw(TAG), W::End]);
}

fn prepare_body<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, CONTENT, 0, code);
    code.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    create(Builtin::StringBuilder, "()V", [], 2, linker, code)?;
    write(class, 0, CONTENT, [W::LocalGet(2)], code);
    code.extend([W::LocalGet(2), W::Else, W::LocalGet(2)]);
    field(class, DELIMITER, 0, code);
    let append = virtual_call(Builtin::StringBuilder, "append", BUILDER_TEXT, linker)?;
    code.extend([W::Call(append), W::End]);
    Ok(())
}

fn receiver(class: u32, local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::RefCastNonNull(HeapType::Concrete(class)),
    ]);
}

fn set(class: u32, field_index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index,
    }
}

fn write(
    class: u32,
    local: u32,
    slot: u32,
    value: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    receiver(class, local, code);
    code.extend(value);
    code.push(set(class, slot));
}

pub(super) fn create_joiner<R: Read + Seek>(
    decorated: bool,
    args: impl IntoIterator<Item = W<'static>>,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    create(
        Builtin::StringJoiner,
        if decorated { DECORATED } else { INIT },
        args,
        result,
        linker,
        code,
    )
}

pub(super) fn create<R: Read + Seek>(
    builtin: Builtin,
    descriptor: &str,
    args: impl IntoIterator<Item = W<'static>>,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.builtin_instance(builtin);
    let target = MethodRef {
        class: builtin.name().into(),
        name: CONSTRUCTOR.into(),
        descriptor: descriptor.into(),
    };
    let init = linker
        .construct(class, &target, class, class)?
        .context("missing join accumulator constructor")?;
    code.extend([W::StructNewDefault(class), W::LocalTee(result)]);
    code.extend(args);
    code.push(W::Call(init));
    Ok(())
}

pub(super) fn string_join<R: Read + Seek>(
    iterable: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const JOINER: u32 = 2;
    const INDEX: u32 = 3;
    const ITERATOR: u32 = 4;
    nonnull(0, linker, code);
    nonnull(1, linker, code);
    create_joiner(false, [W::LocalGet(0)], JOINER, linker, code)?;
    let add = virtual_call(Builtin::StringJoiner, "add", ADD, linker)?;
    if iterable {
        use super::collections::Class;
        let iter = virtual_call(
            Builtin::Collections(Class::Iterable),
            "iterator",
            "()Ljava/util/Iterator;",
            linker,
        )?;
        let next = virtual_call(
            Builtin::Collections(Class::Iterator),
            "next",
            "()Ljava/lang/Object;",
            linker,
        )?;
        let has_next = virtual_call(
            Builtin::Collections(Class::Iterator),
            "hasNext",
            "()Z",
            linker,
        )?;
        let chars = linker
            .classes
            .load_builtin(Builtin::Language(language::Class::CharSequence));
        code.extend([
            W::LocalGet(1),
            W::Call(iter),
            W::LocalSet(ITERATOR),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(ITERATOR),
            W::Call(has_next),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(JOINER),
            W::LocalGet(ITERATOR),
            W::Call(next),
        ]);
        linker.checked_cast(chars, ITERATOR + 1, code);
        code.extend([W::Call(add), W::Drop, W::Br(0), W::End, W::End]);
    } else {
        let array = linker
            .classes
            .reference_array()
            .context("missing join array storage")?;
        code.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(INDEX),
            W::LocalGet(1),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(JOINER),
            W::LocalGet(1),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::LocalGet(INDEX),
            W::ArrayGet(array),
            W::Call(add),
            W::Drop,
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(INDEX),
            W::Br(0),
            W::End,
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(JOINER),
        W::Call(virtual_call(
            Builtin::StringJoiner,
            "toString",
            TEXT,
            linker,
        )?),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD])
}
