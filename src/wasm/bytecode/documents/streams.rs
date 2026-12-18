//! In-memory output streams and charset conversion for the Java runtime.

mod byte_output;
mod charset_names;
mod charset_transfer;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{AbstractHeapType, BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{
        BRIDGE, FINAL, MethodRef, PROTECTED, PUBLIC, STATIC, SYNCHRONIZED, SYNTHETIC,
    },
    wasm::archive_runtime::Import,
};

use super::{
    Builtin, Class, Class::*, Linker, PAYLOAD, cast, field, instance, nonnull, standard,
    virtual_call,
};
use crate::wasm::bytecode::{exceptions, instant::static_call, nio::Class as Nio};
use charset_transfer::{DECODE, ENCODE, ENCODE_STRING};

const NONE: W<'static> = W::RefNull(HeapType::Abstract {
    shared: false,
    ty: AbstractHeapType::None,
});
const STRING: &str = "()Ljava/lang/String;";
const UNSUPPORTED: Builtin = Builtin::Document(UnsupportedEncoding);
const BOUNDS: Builtin = Builtin::IndexOutOfBoundsException;
pub(in crate::wasm::bytecode) const BYTE_BUFFER: u32 = 0;
pub(in crate::wasm::bytecode) const BYTE_COUNT: u32 = 1;
pub(in crate::wasm::bytecode) fn charsets(release: u16) -> &'static [&'static str] {
    const NAMES: &[&str] = &[
        "US_ASCII",
        "ISO_8859_1",
        "UTF_8",
        "UTF_16",
        "UTF_16BE",
        "UTF_16LE",
        "UTF_32",
        "UTF_32BE",
        "UTF_32LE",
    ];
    if release >= 22 { NAMES } else { &NAMES[..6] }
}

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
    WriteArray,
    WriteBytes,
    OutputSize,
    Reset,
    Bytes,
    Text(CharsetArg),
    HighByte,
    WriteTo,
    CharsetCheckName,
    CharsetLookup,
    CharsetGet,
    CharsetFallback,
    CharsetDefault,
    CharsetAvailable,
    CharsetName,
    CharsetRegistered,
    CharsetContains,
    CharsetInit,
    CharsetAliases,
    CharsetSupported,
    CharsetEquals,
    CharsetCompare(bool),
    CharsetHash,
    CharsetNewDecoder,
    CharsetCanEncode,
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
        (ByteArrayOutput, "write", "([BII)V") => Self::WriteArray,
        (ByteArrayOutput, "writeBytes", "([B)V") => Self::WriteBytes,
        (ByteArrayOutput, "size", "()I") => Self::OutputSize,
        (ByteArrayOutput, "reset", "()V") => Self::Reset,
        (ByteArrayOutput, "toByteArray", "()[B") => Self::Bytes,
        (ByteArrayOutput, "writeTo", "(Ljava/io/OutputStream;)V") => Self::WriteTo,
        (ByteArrayOutput, "toString", "(I)Ljava/lang/String;") => Self::HighByte,
        (ByteArrayOutput, "toString", STRING) => Self::Text(CharsetArg::Default),
        (ByteArrayOutput, "toString", "(Ljava/lang/String;)Ljava/lang/String;") => Self::Text(CharsetArg::Name),
        (ByteArrayOutput, "toString", "(Ljava/nio/charset/Charset;)Ljava/lang/String;") => Self::Text(CharsetArg::Object),
        (ByteArrayOutput, "flush" | "close", "()V") => Self::Noop,
        (Charset, "checkName", "(Ljava/lang/String;)V") => Self::CharsetCheckName,
        (Charset, "lookup", "(Ljava/lang/String;)Ljava/nio/charset/Charset;") => Self::CharsetLookup,
        (Charset, "forName", "(Ljava/lang/String;)Ljava/nio/charset/Charset;") => Self::CharsetGet,
        (Charset, "forName", "(Ljava/lang/String;Ljava/nio/charset/Charset;)Ljava/nio/charset/Charset;") => Self::CharsetFallback,
        (Charset, "availableCharsets", "()Ljava/util/SortedMap;") => Self::CharsetAvailable,
        (Charset, "defaultCharset", "()Ljava/nio/charset/Charset;") => Self::CharsetDefault,
        (Charset, "isSupported", "(Ljava/lang/String;)Z") => Self::CharsetSupported,
        (Charset, "name" | "displayName" | "toString", STRING) => Self::CharsetName,
        (Charset, "<init>", "(Ljava/lang/String;[Ljava/lang/String;)V") => Self::CharsetInit,
        (Charset, "displayName", "(Ljava/util/Locale;)Ljava/lang/String;") => Self::CharsetName,
        (Charset, "isRegistered", "()Z") => Self::CharsetRegistered,
        (Charset, "contains", "(Ljava/nio/charset/Charset;)Z") => Self::CharsetContains,
        (Charset, "aliases", "()Ljava/util/Set;") => Self::CharsetAliases,
        (Charset, "equals", "(Ljava/lang/Object;)Z") => Self::CharsetEquals,
        (Charset, "compareTo", "(Ljava/nio/charset/Charset;)I" | "(Ljava/lang/Object;)I") => Self::CharsetCompare(descriptor == "(Ljava/lang/Object;)I"),
        (Charset, "hashCode", "()I") => Self::CharsetHash,
        (Charset, "newDecoder", "()Ljava/nio/charset/CharsetDecoder;") => Self::CharsetNewDecoder,
        (Charset, "canEncode", "()Z") => Self::CharsetCanEncode,
        (Charset, "newEncoder", "()Ljava/nio/charset/CharsetEncoder;") => Self::CharsetNewEncoder,
        (Charset, "decode", DECODE) => Self::CharsetTransfer(true, false),
        (Charset, "encode", ENCODE | ENCODE_STRING) => Self::CharsetTransfer(false, descriptor == ENCODE_STRING),
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub(super) fn flags(self, _: Class) -> u16 {
        if matches!(self, Self::CharsetCheckName | Self::CharsetLookup) {
            return crate::java::classfile::PRIVATE | STATIC;
        }
        if matches!(self, Self::CharsetInit) {
            return PROTECTED;
        }
        PUBLIC
            | match self {
                Self::WriteArray
                | Self::WriteUnit
                | Self::Bytes
                | Self::OutputSize
                | Self::Reset
                | Self::WriteTo
                | Self::Text(_)
                | Self::HighByte => SYNCHRONIZED,
                Self::CharsetGet
                | Self::CharsetFallback
                | Self::CharsetAvailable
                | Self::CharsetDefault
                | Self::CharsetSupported => STATIC,
                Self::CharsetCompare(true) => BRIDGE | SYNTHETIC,
                Self::CharsetCompare(false)
                | Self::CharsetEquals
                | Self::CharsetHash
                | Self::CharsetRegistered
                | Self::CharsetAliases
                | Self::CharsetTransfer(_, _) => FINAL,
                _ => 0,
            }
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::WriteBytes | Self::Text(CharsetArg::Object) => 11,
            Self::CharsetFallback => 18,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::CharsetNewDecoder => {
                return Ok(super::super::nio::charset_decoder::create(
                    class, linker, code,
                ));
            }
            Self::CharsetCanEncode => {
                decode_only(0, linker, code);
                code.push(W::I32Eqz);
            }
            Self::CharsetNewEncoder => {
                return super::super::nio::charset_encoder::create(class, linker, code);
            }
            Self::CharsetTransfer(decode, string) => {
                return charset_transfer::emit(decode, string, class, linker, code);
            }
            Self::NewBuffer(explicit) => return byte_output::init(class, explicit, linker, code),
            Self::WriteUnit | Self::WriteArray => {
                return byte_output::write(class, matches!(self, Self::WriteArray), linker, code);
            }
            Self::WriteBytes => {
                let array = linker.classes.load("[B")?;
                nonnull(1, linker, code);
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::LocalGet(1),
                    cast(array),
                    W::ArrayLen,
                    W::Call(virtual_call(
                        Builtin::Document(ByteArrayOutput),
                        "write",
                        "([BII)V",
                        linker,
                    )?),
                ]);
            }
            Self::OutputSize => field(class, BYTE_COUNT, 0, code),
            Self::Reset => code.extend([
                W::LocalGet(0),
                cast(class),
                W::I32Const(0),
                store(class, BYTE_COUNT),
            ]),
            Self::Bytes => byte_output::snapshot(class, linker, code)?,
            Self::Text(arg) => return byte_output::text(class, Some(arg), linker, code),
            Self::HighByte => return byte_output::text(class, None, linker, code),
            Self::WriteTo => {
                // Java 21 copies under the monitor and releases it before calling
                // user code on a virtual thread. Platform threads keep the lock.
                let split_lock = linker.classes.target_release() == 21;
                if split_lock {
                    code.extend([
                        W::Call(linker.current_thread()),
                        W::Call(virtual_call(Builtin::Thread, "isVirtual", "()Z", linker)?),
                        W::If(BlockType::Empty),
                    ]);
                    let start = code.len();
                    byte_output::snapshot(class, linker, code)?;
                    code.push(W::LocalSet(2));
                    super::synchronize(
                        start,
                        2,
                        None,
                        vec![PAYLOAD],
                        [W::LocalGet(0)],
                        linker,
                        code,
                    );
                    nonnull(1, linker, code);
                    code.extend([
                        W::LocalGet(1),
                        W::LocalGet(2),
                        W::Call(virtual_call(
                            Builtin::OutputStream,
                            "write",
                            "([B)V",
                            linker,
                        )?),
                        W::Return,
                        W::End,
                    ]);
                }
                let start = code.len();
                nonnull(1, linker, code);
                code.push(W::LocalGet(1));
                field(class, BYTE_BUFFER, 0, code);
                code.push(W::I32Const(0));
                field(class, BYTE_COUNT, 0, code);
                code.push(W::Call(virtual_call(
                    Builtin::OutputStream,
                    "write",
                    "([BII)V",
                    linker,
                )?));
                if split_lock {
                    return Ok(super::synchronize(
                        start,
                        2,
                        None,
                        vec![PAYLOAD],
                        [W::LocalGet(0)],
                        linker,
                        code,
                    ));
                }
                return Ok(Vec::new());
            }
            Self::CharsetCheckName => return charset_names::check_name(linker, code),
            Self::CharsetLookup => return charset_names::lookup(class, linker, code),
            Self::CharsetGet | Self::CharsetFallback | Self::CharsetSupported => {
                return charset_names::public_lookup(self, class, linker, code);
            }
            Self::CharsetAvailable => return charset_names::available(class, linker, code),
            Self::CharsetDefault => return charset_names::default_charset(linker, code),
            Self::CharsetName => field(class, 0, 0, code),
            Self::CharsetRegistered => charset_names::registered(class, linker, code)?,
            Self::CharsetContains => return charset_names::contains(class, linker, code),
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
        }
        Ok(Vec::new())
    }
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
    invalid_range(total, offset, count, code);
    reject(BOUNDS, linker, code);
}

fn invalid_range(total: u32, offset: u32, count: u32, code: &mut Vec<W<'static>>) {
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

// Host codecs use canonical labels. Resolve Java-specific aliases for the
// target release even if the deployment needs no service-provider lookup.
pub(in crate::wasm::bytecode) fn codec_label<R: Read + Seek>(
    arg: CharsetArg,
    local: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if !matches!(arg, CharsetArg::Name) {
        return charset_arg(arg, local, linker, code);
    }
    if linker.classes.declares_charset_provider() {
        // custom_charset already resolved the name, including provider cache effects.
        return charset_arg(CharsetArg::Object, scratch, linker, code);
    }
    charset_arg(arg, local, linker, code)?;
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::JavaCharsetName)),
        W::LocalTee(scratch),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    unsupported_encoding(local, linker, code);
    code.extend([
        W::End,
        W::LocalGet(scratch),
        W::RefCastNonNull(crate::wasm::bytecode::arrays::ARRAY_HEAP),
    ]);
    Ok(())
}

fn result_array<R: Read + Seek>(
    result: u32,
    name: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalSet(result));
    if let Some(name) = name {
        code.extend([W::LocalGet(result), W::RefIsNull, W::If(BlockType::Empty)]);
        unsupported_encoding(name, linker, code);
        code.push(W::End);
    }
    code.push(W::LocalGet(result));
}

pub(in crate::wasm::bytecode) fn charset_constant<R: Read + Seek>(
    name: &str,
    linker: &mut Linker<R>,
) -> (u32, [W<'static>; 3]) {
    let label = name.replace('_', "-");
    let literal = linker
        .string_literal(&label.encode_utf16().collect::<Vec<_>>())
        .1;
    let kind = crate::wasm::archive_runtime::charsets::registry(linker.classes.target_release())
        .encoding_kind(&label)
        .expect("standard charset has a registered codec");
    (
        instance(Charset, linker),
        [W::Call(literal), W::I32Const(kind), W::RefI31],
    )
}

fn unsupported_encoding<R: Read + Seek>(
    name: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(exceptions::new_throwable(
        linker.exception(UNSUPPORTED),
        NONE,
        W::LocalGet(name),
        false,
    ));
    code.push(W::Throw(exceptions::TAG));
}

pub(in crate::wasm::bytecode) fn lookup_charset<R: Read + Seek>(
    local: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    // Translate only the two lookup failures.
    // Other provider exceptions must reach the original Java caller.
    nonnull(local, linker, code);
    let string = linker.runtime_string();
    let lookup = static_call(
        string,
        Builtin::Document(Charset),
        "forName",
        "(Ljava/lang/String;)Ljava/nio/charset/Charset;",
        linker,
    )?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(local),
        W::Call(lookup),
        W::LocalSet(scratch),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(scratch),
        W::RefTestNonNull(HeapType::Concrete(
            linker.exception(Builtin::IllegalCharsetNameException),
        )),
        W::LocalGet(scratch),
        W::RefTestNonNull(HeapType::Concrete(
            linker.exception(Builtin::UnsupportedCharsetException),
        )),
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    unsupported_encoding(local, linker, code);
    code.extend([
        W::End,
        W::LocalGet(scratch),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(())
}

// Open the application-code branch only for a Charset subclass. Registry
// entries use the exact Charset runtime type and keep the host codec path.
pub(in crate::wasm::bytecode) fn custom_charset<R: Read + Seek>(
    arg: CharsetArg,
    local: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Option<u32>> {
    let cs = match arg {
        CharsetArg::Default => return Ok(None),
        CharsetArg::Name if !linker.classes.declares_charset_provider() => return Ok(None),
        CharsetArg::Object => {
            nonnull(local, linker, code);
            local
        }
        CharsetArg::Name => {
            lookup_charset(local, scratch, linker, code)?;
            scratch
        }
    };
    let charset = instance(Charset, linker);
    code.extend([
        W::LocalGet(cs),
        W::Call(linker.object_class_function()),
        W::Call(linker.class_mirror(charset).1),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    Ok(Some(cs))
}

fn decode_buffer<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    code.extend([
        W::Call(virtual_call(
            Builtin::Document(Charset),
            "decode",
            DECODE,
            linker,
        )?),
        W::Call(virtual_call(
            Builtin::Nio(Nio::CharBuffer),
            "toString",
            STRING,
            linker,
        )?),
    ]);
    Ok(())
}

// Capture the tag in a stack local before aliases() can replace it. On
// misses keep the original class check, provider dispatch and label lookup.
fn begin_known_codec<R: Read + Seek>(
    local: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    nonnull(local, linker, code);
    field(
        instance(Charset, linker),
        charset_names::ALIASES,
        local,
        code,
    );
    code.extend([
        W::LocalTee(scratch),
        W::RefTestNonNull(HeapType::I31),
        W::If(BlockType::Empty),
    ]);
}

fn codec_id(scratch: u32) -> [W<'static>; 3] {
    [
        W::LocalGet(scratch),
        W::RefCastNonNull(HeapType::I31),
        W::I31GetU,
    ]
}

fn check_decode_input<R: Read + Seek>(
    bytes: u32,
    length: u32,
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        cast(bytes),
        W::ArrayLen,
        W::LocalSet(length),
    ]);
    if range {
        invalid_range(length, 2, 3, code);
        reject(Builtin::StringIndexOutOfBoundsException, linker, code);
    }
}

fn decode_source(class: u32, bytes: u32, length: u32, range: bool, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), cast(class), W::LocalGet(1), cast(bytes)]);
    if range {
        code.extend([W::LocalGet(2), W::LocalGet(3)]);
    } else {
        code.extend([W::I32Const(0), W::LocalGet(length)]);
    }
}

pub(in crate::wasm::bytecode) fn known_string_decoding<R: Read + Seek>(
    range: bool,
    linker: &mut Linker<R>,
) -> Result<(
    crate::wasm::bytecode::Signature,
    crate::wasm::bytecode::Body,
)> {
    use crate::wasm::bytecode::{Body, Signature, Value};
    let string = linker.runtime_string();
    let bytes = linker.classes.load("[B")?;
    let mut params = vec![Value::Ref(string), Value::Ref(bytes)];
    if range {
        params.extend([Value::Int; 2]);
    }
    let kind = params.len() as u32;
    params.push(Value::Int);
    let length = kind + 1;
    let mut code = Vec::new();
    check_decode_input(bytes, length, range, linker, &mut code);
    decode_source(string, bytes, length, range, &mut code);
    code.push(W::LocalGet(kind));
    template("[C", linker, &mut code)?;
    code.extend([
        W::Call(linker.import(Import::TextDecodeKnown)),
        store(string, 0),
        W::End,
    ]);
    Ok((
        Signature {
            params,
            result: None,
        },
        Body::new([ValType::I32], code),
    ))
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
    check_decode_input(bytes, length, range, linker, code);
    if matches!(arg, CharsetArg::Object) {
        begin_known_codec(charset, result, linker, code);
        decode_source(class, bytes, length, range, code);
        code.extend(codec_id(result));
        template("[C", linker, code)?;
        code.extend([
            W::Call(linker.import(Import::TextDecodeKnown)),
            store(class, 0),
            W::Return,
            W::End,
        ]);
    }
    if let Some(cs) = custom_charset(arg, charset, result, linker, code)? {
        code.extend([W::LocalGet(0), cast(class), W::LocalGet(cs), W::LocalGet(1)]);
        if range {
            code.extend([W::LocalGet(2), W::LocalGet(3)]);
        } else {
            code.extend([W::I32Const(0), W::LocalGet(length)]);
        }
        code.extend([W::Call(static_call(
            class,
            Builtin::Nio(Nio::ByteBuffer),
            "wrap",
            "([BII)Ljava/nio/ByteBuffer;",
            linker,
        )?)]);
        decode_buffer(linker, code)?;
        code.extend(standard::backing(class, linker.classes.load("[C")?));
        code.extend([store(class, 0), W::Return, W::End]);
    }
    decode_source(class, bytes, length, range, code);
    codec_label(arg, charset, result, linker, code)?;
    template("[C", linker, code)?;
    code.push(W::Call(linker.import(Import::TextDecode)));
    result_array(
        result,
        matches!(arg, CharsetArg::Name).then_some(charset),
        linker,
        code,
    );
    code.push(store(class, 0));
    Ok(vec![ValType::I32, PAYLOAD])
}

/// The caller has proved that the name is a built-in constant. Preserve the
/// argument evaluation and the receiver check, and always produce fresh bytes.
pub(in crate::wasm::bytecode) fn known_string_encoding<R: Read + Seek>(
    kind: i32,
    linker: &mut Linker<R>,
) -> Result<(
    crate::wasm::bytecode::Signature,
    crate::wasm::bytecode::Body,
)> {
    use crate::wasm::bytecode::{Body, Signature, Value};
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let bytes = linker.classes.load("[B")?;
    let mut code = Vec::new();
    nonnull(0, linker, &mut code);
    nonnull(1, linker, &mut code);
    code.extend(standard::text(0, string, chars));
    code.push(W::I32Const(kind));
    template("[B", linker, &mut code)?;
    code.extend([W::Call(linker.import(Import::TextEncodeKnown)), W::End]);
    Ok((
        Signature {
            params: vec![Value::Ref(string); 2],
            result: Some(Value::Ref(bytes)),
        },
        Body::new([], code),
    ))
}

const DECODE_ONLY: [(i32, &str); 2] = [
    (encoding_rs::java::iso2022::CN, "ISO-2022-CN"),
    (encoding_rs::java::iso2022::AUTO, "x-JISAutoDetect"),
];

// The built-in decoders have no corresponding encoder. Custom providers
// use their own newEncoder even if they have the same canonical name.
fn decode_only<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let class = instance(Charset, linker);
    // aliases() replaces the cached codec ID with an immutable Set.
    field(class, charset_names::ALIASES, local, code);
    code.extend([
        W::RefTestNonNull(HeapType::I31),
        W::If(BlockType::Result(ValType::I32)),
    ]);
    for (id, _) in DECODE_ONLY {
        field(class, charset_names::ALIASES, local, code);
        code.extend([W::I32Const(id), W::RefI31, W::RefEq]);
    }
    code.extend([
        W::I32Or,
        W::Else,
        W::LocalGet(local),
        W::Call(linker.object_class_function()),
        W::Call(linker.class_mirror(class).1),
        W::RefEq,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    for (_, name) in DECODE_ONLY {
        field(class, 0, local, code);
        code.extend([
            W::Call(crate::wasm::bytecode::concat::word(name, linker)),
            W::Call(linker.string_equals()),
        ]);
    }
    code.extend([W::I32Or, W::Else, W::I32Const(0), W::End, W::End]);
}

pub(in crate::wasm::bytecode) fn require_encoder<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    decode_only(local, linker, code);
    reject(Builtin::UnsupportedOperationException, linker, code);
}

pub(in crate::wasm::bytecode) fn encoder_label<R: Read + Seek>(
    arg: CharsetArg,
    local: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    codec_label(arg, local, scratch, linker, code)?;
    match arg {
        CharsetArg::Name => {
            // Only recheck canonical labels of a possible decode-only length.
            let array = linker.classes.load("[C")?;
            code.push(W::LocalSet(scratch));
            for (id, name) in DECODE_ONLY {
                code.extend([
                    W::LocalGet(scratch),
                    cast(array),
                    W::ArrayLen,
                    W::I32Const(name.len() as i32),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::LocalGet(scratch),
                    cast(array),
                    W::I32Const(i32::from(linker.classes.target_release())),
                    W::Call(linker.import(Import::CharsetKindFor)),
                    W::I32Const(id),
                    W::I32Eq,
                ]);
                reject(Builtin::UnsupportedOperationException, linker, code);
                code.push(W::End);
            }
            code.extend([W::LocalGet(scratch), cast(array)]);
        }
        CharsetArg::Object => require_encoder(local, linker, code),
        CharsetArg::Default => {}
    }
    Ok(())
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
    if matches!(arg, CharsetArg::Object) {
        begin_known_codec(1, result, linker, code);
        for (id, _) in DECODE_ONLY {
            code.extend([W::LocalGet(result), W::I32Const(id), W::RefI31, W::RefEq]);
        }
        code.push(W::I32Or);
        reject(Builtin::UnsupportedOperationException, linker, code);
        code.extend(standard::text(
            0,
            linker.runtime_string(),
            linker.classes.load("[C")?,
        ));
        code.extend(codec_id(result));
        template("[B", linker, code)?;
        code.extend([
            W::Call(linker.import(Import::TextEncodeKnown)),
            W::Return,
            W::End,
        ]);
    }
    if let Some(cs) = custom_charset(arg, 1, result, linker, code)? {
        let bytes = linker.classes.load("[B")?;
        code.extend([
            W::LocalGet(cs),
            W::LocalGet(0),
            W::Call(virtual_call(
                Builtin::Document(Charset),
                "encode",
                ENCODE_STRING,
                linker,
            )?),
            W::LocalTee(result),
            W::LocalGet(result),
            W::Call(virtual_call(
                Builtin::Nio(Nio::Buffer),
                "remaining",
                "()I",
                linker,
            )?),
            W::ArrayNewDefault(bytes),
            W::LocalTee(result),
            W::Call(virtual_call(
                Builtin::Nio(Nio::ByteBuffer),
                "get",
                "([B)Ljava/nio/ByteBuffer;",
                linker,
            )?),
            W::Drop,
            W::LocalGet(result),
            W::Return,
            W::End,
        ]);
    }
    code.extend(standard::text(
        0,
        linker.runtime_string(),
        linker.classes.load("[C")?,
    ));
    encoder_label(arg, 1, result, linker, code)?;
    template("[B", linker, code)?;
    code.push(W::I32Const(i32::from(linker.classes.target_release())));
    code.push(W::Call(linker.import(Import::TextEncodeFor)));
    result_array(
        result,
        matches!(arg, CharsetArg::Name).then_some(1),
        linker,
        code,
    );
    Ok(vec![PAYLOAD])
}
