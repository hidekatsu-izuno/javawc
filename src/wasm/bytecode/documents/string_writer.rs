//! A StringWriter and its exposed StringBuffer share the same guest object.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{BRIDGE, MethodRef, PUBLIC, SYNTHETIC},
    wasm::bytecode::{concat, exceptions, language, writers},
};

use super::{Builtin, Class, Class::StringWriter, Linker, cast, field, nonnull, virtual_call};

const BUFFER: Builtin = Builtin::StringBuffer;
const WRITER: Builtin = Builtin::Document(StringWriter);
const SEQUENCE: Builtin = Builtin::Language(language::Class::CharSequence);
const CHAR_APPEND: &str = "(C)Ljava/io/StringWriter;";
const SEQUENCE_APPEND: &str = "(Ljava/lang/CharSequence;)Ljava/io/StringWriter;";
const RANGE_APPEND: &str = "(Ljava/lang/CharSequence;II)Ljava/io/StringWriter;";

#[derive(Clone, Copy)]
pub(super) enum Append {
    Unit,
    Sequence,
    Range,
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Constructor(bool),
    Buffer,
    Text,
    Unit,
    Characters,
    WriteText(bool),
    Append(Append, bool),
    Noop,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (StringWriter, "<init>", "()V" | "(I)V") => Self::Constructor(descriptor == "(I)V"),
        (StringWriter, "getBuffer", "()Ljava/lang/StringBuffer;") => Self::Buffer,
        (StringWriter, "toString", "()Ljava/lang/String;") => Self::Text,
        (StringWriter, "write", "(I)V") => Self::Unit,
        (StringWriter, "write", "([CII)V") => Self::Characters,
        (StringWriter, "write", "(Ljava/lang/String;)V" | "(Ljava/lang/String;II)V") => Self::WriteText(descriptor == "(Ljava/lang/String;II)V"),
        (StringWriter, "append", CHAR_APPEND | "(C)Ljava/io/Writer;" | "(C)Ljava/lang/Appendable;") => Self::Append(Append::Unit, descriptor != CHAR_APPEND),
        (StringWriter, "append", SEQUENCE_APPEND | "(Ljava/lang/CharSequence;)Ljava/io/Writer;" | "(Ljava/lang/CharSequence;)Ljava/lang/Appendable;") => Self::Append(Append::Sequence, descriptor != SEQUENCE_APPEND),
        (StringWriter, "append", RANGE_APPEND | "(Ljava/lang/CharSequence;II)Ljava/io/Writer;" | "(Ljava/lang/CharSequence;II)Ljava/lang/Appendable;") => Self::Append(Append::Range, descriptor != RANGE_APPEND),
        (StringWriter, "flush" | "close", "()V") => Self::Noop,
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Append(_, true)) {
                BRIDGE | SYNTHETIC
            } else {
                0
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Constructor(explicit) => {
                construct(class, explicit, linker, code)?;
                return Ok(vec![super::PAYLOAD]);
            }
            Self::Buffer => field(class, writers::OUT, 0, code),
            Self::Text => {
                field(class, writers::OUT, 0, code);
                code.push(W::Call(virtual_call(
                    BUFFER,
                    "toString",
                    "()Ljava/lang/String;",
                    linker,
                )?));
            }
            Self::Unit => {
                field(class, writers::OUT, 0, code);
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(0xffff),
                    W::I32And,
                    W::Call(virtual_call(
                        BUFFER,
                        "append",
                        "(C)Ljava/lang/StringBuffer;",
                        linker,
                    )?),
                    W::Drop,
                ]);
            }
            Self::Characters => return write_characters(class, linker, code),
            Self::WriteText(range) => write_text(class, range, linker, code)?,
            Self::Append(kind, bridge) => append(kind, bridge, linker, code)?,
            Self::Noop => {}
        }
        Ok(Vec::new())
    }
}

fn construct<R: Read + Seek>(
    class: u32,
    explicit: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if explicit {
        code.extend([
            W::LocalGet(1),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        let message = concat::word("Negative buffer size", linker);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::Call(message),
            code,
        );
        code.push(W::End);
    }
    let buffer = linker.builtin_instance(BUFFER);
    let init = linker
        .construct(
            class,
            &MethodRef {
                class: BUFFER.name().into(),
                name: "<init>".into(),
                descriptor: "(I)V".into(),
            },
            buffer,
            buffer,
        )?
        .expect("StringBuffer constructor");
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::StructNewDefault(buffer),
        W::LocalTee(1 + u32::from(explicit)),
    ]);
    code.extend([
        if explicit {
            W::LocalGet(1)
        } else {
            W::I32Const(16)
        },
        W::Call(init),
        W::LocalGet(1 + u32::from(explicit)),
        W::StructSet {
            struct_type_index: class,
            field_index: writers::OUT,
        },
    ]);
    writers::init_lock(class, 1 + u32::from(explicit), code);
    Ok(())
}

fn write_characters<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LENGTH: u32 = 4;
    let chars = linker.classes.load("[C")?;
    let release = linker.classes.target_release();
    if release < 21 {
        code.extend([
            W::LocalGet(2),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        super::throw(Builtin::IndexOutOfBoundsException, linker, code);
        code.push(W::End);
    }
    if release >= 17 {
        code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
        let message = concat::word(
            "Cannot read the array length because \"cbuf\" is null",
            linker,
        );
        exceptions::throw_new_with_message(
            linker.exception(Builtin::NullPointerException),
            W::Call(message),
            code,
        );
        code.push(W::End);
    } else {
        nonnull(1, linker, code);
    }
    code.extend([
        W::LocalGet(1),
        cast(chars),
        W::ArrayLen,
        W::LocalSet(LENGTH),
    ]);
    if release < 21 {
        super::streams::check_range(LENGTH, 2, 3, linker, code);
    } else {
        let bounds = linker.call(
            class,
            &MethodRef {
                class: Builtin::Objects.name().into(),
                name: "checkFromIndexSize".into(),
                descriptor: "(III)I".into(),
            },
            false,
        )?;
        code.extend([
            W::LocalGet(2),
            W::LocalGet(3),
            W::LocalGet(LENGTH),
            W::Call(bounds),
            W::Drop,
        ]);
    }
    field(class, writers::OUT, 0, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(
            BUFFER,
            "append",
            "([CII)Ljava/lang/StringBuffer;",
            linker,
        )?),
        W::Drop,
    ]);
    Ok(vec![ValType::I32])
}

fn write_text<R: Read + Seek>(
    class: u32,
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, writers::OUT, 0, code);
    code.push(W::LocalGet(1));
    let mut descriptor = "(Ljava/lang/String;)Ljava/lang/StringBuffer;";
    if range {
        code.extend([W::LocalGet(2), W::LocalGet(2), W::LocalGet(3), W::I32Add]);
        if linker.classes.target_release() == 8 {
            code.push(W::Call(virtual_call(
                Builtin::String,
                "substring",
                "(II)Ljava/lang/String;",
                linker,
            )?));
        } else {
            descriptor = "(Ljava/lang/CharSequence;II)Ljava/lang/StringBuffer;";
        }
    }
    code.extend([
        W::Call(virtual_call(BUFFER, "append", descriptor, linker)?),
        W::Drop,
    ]);
    Ok(())
}

fn append<R: Read + Seek>(
    kind: Append,
    bridge: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::LocalGet(0));
    if bridge {
        let (descriptor, arguments) = match kind {
            Append::Unit => (CHAR_APPEND, 1),
            Append::Sequence => (SEQUENCE_APPEND, 1),
            Append::Range => (RANGE_APPEND, 3),
        };
        code.extend((1..=arguments).map(W::LocalGet));
        code.push(W::Call(virtual_call(WRITER, "append", descriptor, linker)?));
        return Ok(());
    }
    match kind {
        Append::Unit => code.extend([
            W::LocalGet(1),
            W::Call(virtual_call(WRITER, "write", "(I)V", linker)?),
            W::LocalGet(0),
        ]),
        Append::Sequence => {
            concat::object_string(1, linker, code)?;
            append_string(linker, code)?;
        }
        Append::Range => {
            code.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Result(super::PAYLOAD)),
                W::Call(concat::word("null", linker)),
                W::Else,
                W::LocalGet(1),
                W::End,
                W::LocalGet(2),
                W::LocalGet(3),
                W::Call(virtual_call(
                    SEQUENCE,
                    "subSequence",
                    "(II)Ljava/lang/CharSequence;",
                    linker,
                )?),
            ]);
            if linker.classes.target_release() == 8 {
                code.push(W::Call(virtual_call(
                    SEQUENCE,
                    "toString",
                    "()Ljava/lang/String;",
                    linker,
                )?));
                append_string(linker, code)?;
            } else {
                code.push(W::Call(virtual_call(
                    WRITER,
                    "append",
                    SEQUENCE_APPEND,
                    linker,
                )?));
            }
        }
    }
    Ok(())
}

fn append_string<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    code.extend([
        W::Call(virtual_call(
            WRITER,
            "write",
            "(Ljava/lang/String;)V",
            linker,
        )?),
        W::LocalGet(0),
    ]);
    Ok(())
}
