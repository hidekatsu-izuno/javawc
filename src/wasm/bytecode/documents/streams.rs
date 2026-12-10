//! In-memory output streams and charset conversion for the Java runtime.

mod charset_names;
mod charset_transfer;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{AbstractHeapType, BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{BRIDGE, FINAL, PROTECTED, PUBLIC, STATIC, SYNTHETIC},
    wasm::archive_runtime::Import,
};

use super::{
    Builtin, Class, Class::*, Linker, PAYLOAD, cast, field, instance, nonnull, standard,
    virtual_call,
};
use charset_transfer::{DECODE, ENCODE, ENCODE_STRING};

const NONE: W<'static> = W::RefNull(HeapType::Abstract {
    shared: false,
    ty: AbstractHeapType::None,
});
const STRING: &str = "()Ljava/lang/String;";
const UNSUPPORTED: Builtin = Builtin::Document(UnsupportedEncoding);
const BOUNDS: Builtin = Builtin::IndexOutOfBoundsException;
const ARGUMENT: Builtin = Builtin::IllegalArgumentException;
pub(in crate::wasm::bytecode) const CHARSETS: &[&str] = &[
    "US_ASCII",
    "ISO_8859_1",
    "UTF_8",
    "UTF_16",
    "UTF_16BE",
    "UTF_16LE",
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum CharsetArg {
    Default,
    Name,
    Object,
}

#[derive(Clone, Copy)]
pub(super) enum Op {
    NewBuffer(bool),
    WriteUnit,
    WriteArray(bool),
    WriteBytes,
    OutputSize,
    Reset,
    Bytes,
    Text(CharsetArg),
    WriteTo,
    CharsetGet,
    CharsetDefault,
    CharsetName,
    CharsetInit,
    CharsetAliases,
    CharsetSupported,
    CharsetEquals,
    CharsetCompare(bool),
    CharsetHash,
    CharsetNewDecoder,
    CharsetNewEncoder,
    CharsetTransfer(bool, bool),
    Noop,
}

impl Op {
    runtime_methods! {
        class, name, descriptor => Self;
        (ByteArrayOutput, "<init>", "()V") => Self::NewBuffer(false),
        (ByteArrayOutput, "<init>", "(I)V") => Self::NewBuffer(true),
        (ByteArrayOutput, "write", "(I)V") => Self::WriteUnit,
        (ByteArrayOutput, "write", "([BII)V") => Self::WriteArray(true),
        (ByteArrayOutput, "writeBytes", "([B)V") => Self::WriteBytes,
        (ByteArrayOutput, "size", "()I") => Self::OutputSize,
        (ByteArrayOutput, "reset", "()V") => Self::Reset,
        (ByteArrayOutput, "toByteArray", "()[B") => Self::Bytes,
        (ByteArrayOutput, "writeTo", "(Ljava/io/OutputStream;)V") => Self::WriteTo,
        (ByteArrayOutput, "toString", STRING) => Self::Text(CharsetArg::Default),
        (ByteArrayOutput, "toString", "(Ljava/lang/String;)Ljava/lang/String;") => Self::Text(CharsetArg::Name),
        (ByteArrayOutput, "toString", "(Ljava/nio/charset/Charset;)Ljava/lang/String;") => Self::Text(CharsetArg::Object),
        (ByteArrayOutput, "flush" | "close", "()V") => Self::Noop,
        (Charset, "forName", "(Ljava/lang/String;)Ljava/nio/charset/Charset;") => Self::CharsetGet,
        (Charset, "defaultCharset", "()Ljava/nio/charset/Charset;") => Self::CharsetDefault,
        (Charset, "isSupported", "(Ljava/lang/String;)Z") => Self::CharsetSupported,
        (Charset, "name" | "displayName" | "toString", STRING) => Self::CharsetName,
        (Charset, "<init>", "(Ljava/lang/String;[Ljava/lang/String;)V") => Self::CharsetInit,
        (Charset, "aliases", "()Ljava/util/Set;") => Self::CharsetAliases,
        (Charset, "equals", "(Ljava/lang/Object;)Z") => Self::CharsetEquals,
        (Charset, "compareTo", "(Ljava/nio/charset/Charset;)I" | "(Ljava/lang/Object;)I") => Self::CharsetCompare(descriptor == "(Ljava/lang/Object;)I"),
        (Charset, "hashCode", "()I") => Self::CharsetHash,
        (Charset, "newDecoder", "()Ljava/nio/charset/CharsetDecoder;") => Self::CharsetNewDecoder,
        (Charset, "newEncoder", "()Ljava/nio/charset/CharsetEncoder;") => Self::CharsetNewEncoder,
        (Charset, "decode", DECODE) => Self::CharsetTransfer(true, false),
        (Charset, "encode", ENCODE | ENCODE_STRING) => Self::CharsetTransfer(false, descriptor == ENCODE_STRING),
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub(super) fn flags(self, _: Class) -> u16 {
        if matches!(self, Self::CharsetInit) {
            return PROTECTED;
        }
        PUBLIC
            | match self {
                Self::CharsetGet | Self::CharsetDefault | Self::CharsetSupported => STATIC,
                Self::CharsetCompare(true) => BRIDGE | SYNTHETIC,
                Self::CharsetCompare(false)
                | Self::CharsetEquals
                | Self::CharsetHash
                | Self::CharsetAliases
                | Self::CharsetTransfer(_, _) => FINAL,
                _ => 0,
            }
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::WriteBytes | Self::Text(CharsetArg::Object) => 11,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if matches!(self, Self::WriteBytes) {
            return Self::WriteArray(false).emit(class, linker, code);
        }
        match self {
            Self::CharsetNewDecoder => {
                return Ok(super::super::nio::charset_decoder::create(
                    class, linker, code,
                ));
            }
            Self::CharsetNewEncoder => {
                return super::super::nio::charset_encoder::create(class, linker, code);
            }
            Self::CharsetTransfer(decode, string) => {
                return charset_transfer::emit(decode, string, class, linker, code);
            }
            Self::NewBuffer(explicit) => {
                if explicit {
                    code.extend([W::LocalGet(1), W::I32Const(0), W::I32LtS]);
                    reject(ARGUMENT, linker, code);
                }
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(0),
                    W::Call(linker.import(Import::DocumentBuffer)),
                    store(class, 0),
                ]);
            }
            Self::WriteUnit => {
                handle(class, 0, code);
                code.extend([
                    NONE,
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::Call(linker.import(Import::StreamBufferWrite)),
                ]);
            }
            Self::WriteArray(range) => {
                let local = if range { 4 } else { 2 };
                let array = linker.classes.load("[B")?;
                nonnull(1, linker, code);
                code.extend([
                    W::LocalGet(1),
                    W::LocalTee(local),
                    cast(array),
                    W::ArrayLen,
                    W::LocalSet(local + 1),
                ]);
                if range {
                    check_range(local + 1, 2, 3, linker, code);
                }
                handle(class, 0, code);
                code.extend([W::LocalGet(local), cast(array)]);
                if range {
                    code.extend([W::LocalGet(2), W::LocalGet(3)]);
                } else {
                    code.extend([W::I32Const(0), W::LocalGet(local + 1)]);
                }
                code.push(W::Call(linker.import(Import::StreamBufferWrite)));
                return Ok(vec![PAYLOAD, ValType::I32]);
            }
            Self::OutputSize | Self::Reset => {
                handle(class, 0, code);
                code.push(W::Call(linker.import(
                    if matches!(self, Self::OutputSize) {
                        Import::StreamBufferLength
                    } else {
                        Import::StreamBufferClear
                    },
                )));
            }
            Self::Bytes => snapshot(class, linker, code)?,
            Self::Text(arg) => {
                let result = if matches!(arg, CharsetArg::Default) {
                    1
                } else {
                    2
                };
                handle(class, 0, code);
                charset_arg(arg, 1, linker, code)?;
                template("[C", linker, code)?;
                code.push(W::Call(linker.import(Import::StreamBufferText)));
                result_array(result, matches!(arg, CharsetArg::Name), linker, code);
                code.push(W::StructNew(linker.runtime_string()));
                return Ok(vec![PAYLOAD]);
            }
            Self::WriteTo => {
                nonnull(1, linker, code);
                code.push(W::LocalGet(1));
                snapshot(class, linker, code)?;
                code.push(W::Call(virtual_call(
                    Builtin::OutputStream,
                    "write",
                    "([B)V",
                    linker,
                )?));
            }
            Self::CharsetGet | Self::CharsetSupported => {
                return charset_names::lookup(matches!(self, Self::CharsetSupported), linker, code);
            }
            Self::CharsetDefault => return charset_names::default_charset(linker, code),
            Self::CharsetName => field(class, 0, 0, code),
            Self::CharsetInit => return charset_names::construct(class, linker, code),
            Self::CharsetAliases => return charset_names::aliases(class, linker, code),
            Self::CharsetCompare(bridge) => {
                nonnull(1, linker, code);
                if bridge {
                    code.push(W::LocalGet(1));
                    linker.checked_cast(class, 2, code);
                    code.push(W::Drop);
                }
                field(class, 0, 0, code);
                field(class, 0, 1, code);
                code.push(W::Call(virtual_call(
                    Builtin::String,
                    "compareToIgnoreCase",
                    "(Ljava/lang/String;)I",
                    linker,
                )?));
                return Ok(if bridge { vec![PAYLOAD] } else { vec![] });
            }
            Self::CharsetHash => {
                field(class, 0, 0, code);
                code.push(W::Call(virtual_call(
                    Builtin::String,
                    "hashCode",
                    "()I",
                    linker,
                )?));
            }
            Self::CharsetEquals => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                field(class, 0, 0, code);
                field(class, 0, 1, code);
                code.extend([
                    W::Call(linker.string_equals()),
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            }
            Self::Noop => (),
            Self::WriteBytes => unreachable!(),
        }
        Ok(Vec::new())
    }
}

fn snapshot<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    handle(class, 0, code);
    template("[B", linker, code)?;
    code.push(W::Call(linker.import(Import::StreamBufferBytes)));
    Ok(())
}

pub(super) fn handle(class: u32, local: u32, code: &mut Vec<W<'static>>) {
    field(class, 0, local, code);
    code.push(W::RefAsNonNull);
}

pub(super) fn store(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}

pub(super) fn template<R: Read + Seek>(
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(linker.classes.load(name)?),
    ]);
    Ok(())
}

pub(super) fn reject<R: Read + Seek>(
    error: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    super::throw(error, linker, code);
    code.push(W::End);
}

pub(super) fn check_range<R: Read + Seek>(
    total: u32,
    offset: u32,
    count: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(total),
        W::LocalGet(offset),
        W::I32LtU,
        W::LocalGet(total),
        W::LocalGet(offset),
        W::I32Sub,
        W::LocalGet(count),
        W::I32LtU,
        W::I32Or,
    ]);
    reject(BOUNDS, linker, code);
}

pub(in crate::wasm::bytecode) fn charset_arg<R: Read + Seek>(
    arg: CharsetArg,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if matches!(arg, CharsetArg::Default) {
        code.push(NONE);
    } else {
        nonnull(local, linker, code);
        if matches!(arg, CharsetArg::Object) {
            field(instance(Charset, linker), 0, local, code);
            code.extend(standard::backing(
                linker.runtime_string(),
                linker.classes.load("[C")?,
            ));
        } else {
            code.extend(standard::text(
                local,
                linker.runtime_string(),
                linker.classes.load("[C")?,
            ));
        }
    }
    Ok(())
}

fn result_array<R: Read + Seek>(
    result: u32,
    check: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalSet(result));
    if check {
        code.extend([W::LocalGet(result), W::RefIsNull]);
        reject(UNSUPPORTED, linker, code);
    }
    code.push(W::LocalGet(result));
}

pub(in crate::wasm::bytecode) fn charset_constant<R: Read + Seek>(
    name: &str,
    linker: &mut Linker<R>,
) -> (u32, [W<'static>; 2]) {
    let label = name.replace('_', "-");
    let literal = linker
        .string_literal(&label.encode_utf16().collect::<Vec<_>>())
        .1;
    (instance(Charset, linker), [W::Call(literal), NONE])
}

pub(in crate::wasm::bytecode) fn string_decode<R: Read + Seek>(
    class: u32,
    range: bool,
    arg: CharsetArg,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bytes = linker.classes.load("[B")?;
    let charset = if range { 4 } else { 2 };
    let length = charset + u32::from(!matches!(arg, CharsetArg::Default));
    let result = length + 1;
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        cast(bytes),
        W::ArrayLen,
        W::LocalSet(length),
    ]);
    if range {
        check_range(length, 2, 3, linker, code);
    }
    code.extend([W::LocalGet(0), cast(class), W::LocalGet(1), cast(bytes)]);
    if range {
        code.extend([W::LocalGet(2), W::LocalGet(3)]);
    } else {
        code.extend([W::I32Const(0), W::LocalGet(length)]);
    }
    charset_arg(arg, charset, linker, code)?;
    template("[C", linker, code)?;
    code.push(W::Call(linker.import(Import::TextDecode)));
    result_array(result, matches!(arg, CharsetArg::Name), linker, code);
    code.push(store(class, 0));
    Ok(vec![ValType::I32, PAYLOAD])
}

pub(in crate::wasm::bytecode) fn string_encode<R: Read + Seek>(
    arg: CharsetArg,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let result = if matches!(arg, CharsetArg::Default) {
        1
    } else {
        2
    };
    code.extend(standard::text(
        0,
        linker.runtime_string(),
        linker.classes.load("[C")?,
    ));
    charset_arg(arg, 1, linker, code)?;
    template("[B", linker, code)?;
    code.push(W::Call(linker.import(Import::TextEncode)));
    result_array(result, matches!(arg, CharsetArg::Name), linker, code);
    Ok(vec![PAYLOAD])
}
