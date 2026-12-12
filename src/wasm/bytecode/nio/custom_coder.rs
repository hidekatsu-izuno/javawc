//! Charset coders implemented by archive classes. The application owns the
//! loop and buffer positions, while the JDK base class handles error actions.

use super::*;
use crate::java::classfile::PROTECTED;
use crate::wasm::{
    archive_runtime::{charset_decoder as actions, charset_encoder as abi},
    bytecode::{
        concat::word,
        documents::{cast, field, nonnull, virtual_call},
        instant::static_call,
    },
};

const DEC: Class = Decoder(charset_decoder::Class::Decoder);
const ENC: Class = Encoder(charset_encoder::Kind::Base);
const ACTION: Builtin = Builtin::Nio(Decoder(charset_decoder::Class::Action));
const DECODE: &str = "(Ljava/nio/ByteBuffer;Ljava/nio/CharBuffer;)Ljava/nio/charset/CoderResult;";
const ENCODE: &str = "(Ljava/nio/CharBuffer;Ljava/nio/ByteBuffer;)Ljava/nio/charset/CoderResult;";
const CHANGE: &str = "(Ljava/nio/charset/CodingErrorAction;)V";
const FLUSH_BYTES: &str = "(Ljava/nio/ByteBuffer;)Ljava/nio/charset/CoderResult;";
const FLUSH_CHARS: &str = "(Ljava/nio/CharBuffer;)Ljava/nio/charset/CoderResult;";
pub(super) const CUSTOM: i32 = -1;
const KIND: u32 = 4;
const REPLACEMENT: u32 = 1;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Hook,
    Loop,
    Flush,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (DEC | ENC, "<init>", "(Ljava/nio/charset/Charset;FF)V") => Self::Init(false),
        (ENC, "<init>", "(Ljava/nio/charset/Charset;FF[B)V") => Self::Init(true),
        (DEC | ENC, "implReset", "()V") => Self::Hook,
        (DEC | ENC, "implOnMalformedInput" | "implOnUnmappableCharacter", CHANGE) => Self::Hook,
        (DEC, "implReplaceWith", "(Ljava/lang/String;)V") => Self::Hook,
        (ENC, "implReplaceWith", "([B)V") => Self::Hook,
        (DEC, "decodeLoop", DECODE) => Self::Loop,
        (ENC, "encodeLoop", ENCODE) => Self::Loop,
        (DEC, "implFlush", FLUSH_CHARS) => Self::Flush,
        (ENC, "implFlush", FLUSH_BYTES) => Self::Flush,
    }

    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Loop) {
            PROTECTED | ABSTRACT
        } else {
            PROTECTED
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        owner: Class,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init(explicit) => init(owner, explicit, linker, code)?,
            Self::Loop => code.push(W::Unreachable),
            Self::Hook => (),
            Self::Flush => coder_result::common(abi::UNDERFLOW as usize, linker, code),
        }
        Ok(vec![])
    }
}

fn init<R: Read + Seek>(
    owner: Class,
    explicit: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let decoder = owner == DEC;
    let class = linker.classes.load_builtin(Builtin::Nio(owner));
    let (average, max, unit) = if decoder {
        (5, 9, "CharsPerByte")
    } else {
        (7, 8, "BytesPerChar")
    };
    for (param, label) in [(2, "average"), (3, "max")] {
        code.extend([W::LocalGet(param), W::F32Const(0.0.into()), W::F32Le]);
        charset_encoder::reject(
            Builtin::IllegalArgumentException,
            &format!("Non-positive {label}{unit}"),
            linker,
            code,
        );
    }
    code.extend([W::LocalGet(2), W::LocalGet(3), W::F32Gt]);
    charset_encoder::reject(
        Builtin::IllegalArgumentException,
        &format!("average{unit} exceeds max{unit}"),
        linker,
        code,
    );
    let report = linker.object_constant(ACTION, "REPORT");
    code.push(W::Call(linker.initialize(report.owner)));
    for (slot, value) in [
        (0, W::LocalGet(1)),
        (average, W::LocalGet(2)),
        (max, W::LocalGet(3)),
        (KIND, W::I32Const(CUSTOM)),
        (2, W::GlobalGet(report.index)),
        (3, W::GlobalGet(report.index)),
    ] {
        charset_encoder::set_field(class, slot, code, |code| code.push(value));
    }
    code.push(W::LocalGet(0));
    let descriptor = if decoder {
        code.push(W::Call(word("�", linker)));
        "(Ljava/lang/String;)Ljava/nio/charset/CharsetDecoder;"
    } else {
        if explicit {
            code.push(W::LocalGet(4));
        } else {
            let bytes = linker.classes.load("[B")?;
            code.extend([W::I32Const(63), W::I32Const(1), W::ArrayNew(bytes)]);
        }
        "([B)Ljava/nio/charset/CharsetEncoder;"
    };
    code.extend([
        W::Call(virtual_call(
            Builtin::Nio(owner),
            "replaceWith",
            descriptor,
            linker,
        )?),
        W::Drop,
    ]);
    Ok(())
}

pub(super) fn begin(class: u32, code: &mut Vec<W<'static>>) {
    field(class, KIND, 0, code);
    code.extend([W::I32Const(CUSTOM), W::I32Eq, W::If(BlockType::Empty)]);
}

// The inherited coder method is the caller of its protected extension points.
fn protected_call<R: Read + Seek>(
    class: u32,
    owner: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let method = crate::java::classfile::MethodRef {
        class: owner.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.virtual_call(class, &method, false)?.0)
}

pub(super) fn hook<R: Read + Seek>(
    class: u32,
    slot: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let owner = linker.classes.builtin(class).unwrap();
    let (name, desc) = match slot {
        0 => ("implReset", "()V"),
        REPLACEMENT if owner == Builtin::Nio(DEC) => ("implReplaceWith", "(Ljava/lang/String;)V"),
        REPLACEMENT => ("implReplaceWith", "([B)V"),
        2 => ("implOnMalformedInput", CHANGE),
        3 => ("implOnUnmappableCharacter", CHANGE),
        _ => unreachable!(),
    };
    begin(class, code);
    code.push(W::LocalGet(0));
    if slot != 0 {
        code.push(W::LocalGet(1));
    }
    code.extend([
        W::Call(protected_call(class, owner, name, desc, linker)?),
        W::End,
    ]);
    Ok(())
}

pub(super) fn flush<R: Read + Seek>(
    class: u32,
    phase: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let owner = linker.classes.builtin(class).unwrap();
    let desc = if owner == Builtin::Nio(DEC) {
        FLUSH_CHARS
    } else {
        FLUSH_BYTES
    };
    begin(class, code);
    field(class, phase, 0, code);
    code.extend([
        W::I32Const(abi::END),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(protected_call(class, owner, "implFlush", desc, linker)?),
        W::LocalTee(3),
        W::Call(virtual_call(
            coder_result::BUILTIN,
            "isUnderflow",
            "()Z",
            linker,
        )?),
        W::If(BlockType::Empty),
    ]);
    charset_encoder::set_field(class, phase, code, |code| {
        code.push(W::I32Const(abi::FLUSHED))
    });
    code.extend([W::End, W::LocalGet(3), W::Return, W::End, W::End]);
    Ok(())
}

// Both incremental methods have the same local layout up to slot 6.
// The caller has already checked and advanced the coding phase.
pub(super) fn step<R: Read + Seek>(
    class: u32,
    decode: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const ACTION_CODE: u32 = 4;
    const RESULT: u32 = 5;
    const WIDTH: u32 = 6;
    let (owner, name, desc, input, output, put) = if decode {
        (
            DEC,
            "decodeLoop",
            DECODE,
            ByteBuffer,
            CharBuffer,
            "(Ljava/lang/String;)Ljava/nio/CharBuffer;",
        )
    } else {
        (
            ENC,
            "encodeLoop",
            ENCODE,
            CharBuffer,
            ByteBuffer,
            "([B)Ljava/nio/ByteBuffer;",
        )
    };
    let in_layout = Layout::for_storage(input, linker)?;
    let out_layout = Layout::for_storage(output, linker)?;
    let result = linker.classes.load_builtin(coder_result::BUILTIN);
    let action = linker.classes.load_builtin(ACTION);
    begin(class, code);
    code.push(W::Loop(BlockType::Empty));
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(protected_call(
            class,
            Builtin::Nio(owner),
            name,
            desc,
            linker,
        )?),
        W::LocalSet(RESULT),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(RESULT));
    let caught: &[Builtin] = if linker.classes.target_release() <= 11 {
        &[
            Builtin::BufferUnderflowException,
            Builtin::BufferOverflowException,
        ]
    } else {
        &[Builtin::RuntimeException]
    };
    for (i, &error) in caught.iter().enumerate() {
        code.extend([
            W::LocalGet(RESULT),
            W::RefTestNonNull(HeapType::Concrete(linker.exception(error))),
        ]);
        if i != 0 {
            code.push(W::I32Or);
        }
    }
    code.push(W::If(BlockType::Empty));
    let malfunction = linker.exception(Builtin::IoException(
        exceptions::io::Class::CoderMalfunction,
    ));
    exceptions::wrap_cause(malfunction, RESULT, linker, code)?;
    code.extend([
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(RESULT),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    nonnull(RESULT, linker, code);

    // At end of input, an incomplete sequence becomes malformed.
    field(result, coder_result::KIND, RESULT, code);
    code.extend([
        W::I32Eqz,
        W::LocalGet(3),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    in_layout.remaining(1, code);
    code.extend([
        W::LocalTee(WIDTH),
        W::If(BlockType::Empty),
        W::LocalGet(WIDTH),
        W::Call(static_call(
            class,
            coder_result::BUILTIN,
            "malformedForLength",
            "(I)Ljava/nio/charset/CoderResult;",
            linker,
        )?),
        W::LocalSet(RESULT),
        W::End,
        W::End,
    ]);
    field(result, coder_result::KIND, RESULT, code);
    code.extend([
        W::I32Const(abi::MALFORMED),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::LocalGet(RESULT),
        W::Return,
        W::End,
    ]);
    field(result, coder_result::KIND, RESULT, code);
    code.extend([
        W::I32Const(abi::MALFORMED),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(class, 2, 0, code);
    code.push(W::Else);
    field(class, 3, 0, code);
    code.extend([
        W::End,
        cast(action),
        W::StructGet {
            struct_type_index: action,
            field_index: 1,
        },
        W::LocalTee(ACTION_CODE),
        W::I32Const(actions::REPORT),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(RESULT),
        W::Return,
        W::End,
        W::LocalGet(ACTION_CODE),
        W::I32Const(actions::REPLACE),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    out_layout.remaining(2, code);
    field(class, REPLACEMENT, 0, code);
    if decode {
        code.push(W::Call(virtual_call(
            Builtin::String,
            "length",
            "()I",
            linker,
        )?));
    } else {
        code.extend([
            W::RefCastNonNull(crate::wasm::bytecode::arrays::ARRAY_HEAP),
            W::ArrayLen,
        ]);
    }
    code.extend([W::I32LtU, W::If(BlockType::Empty)]);
    coder_result::common(abi::OVERFLOW as usize, linker, code);
    code.extend([W::Return, W::End, W::LocalGet(2)]);
    field(class, REPLACEMENT, 0, code);
    code.extend([
        W::Call(virtual_call(Builtin::Nio(output), "put", put, linker)?),
        W::Drop,
        W::End,
    ]);
    code.push(W::LocalGet(1));
    in_layout.get(1, POSITION, code);
    field(result, coder_result::LENGTH, RESULT, code);
    code.extend([
        W::I32Add,
        W::Call(virtual_call(
            Builtin::Nio(Buffer),
            "position",
            "(I)Ljava/nio/Buffer;",
            linker,
        )?),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

pub(super) fn legal<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let charset = Builtin::Document(crate::wasm::bytecode::documents::Class::Charset);
    begin(class, code);
    exceptions::open_catch(code);
    field(class, 0, 0, code);
    code.extend([
        W::Call(virtual_call(
            charset,
            "newDecoder",
            "()Ljava/nio/charset/CharsetDecoder;",
            linker,
        )?),
        W::LocalGet(1),
        W::Call(static_call(
            class,
            Builtin::Nio(ByteBuffer),
            "wrap",
            "([B)Ljava/nio/ByteBuffer;",
            linker,
        )?),
        W::Call(virtual_call(
            Builtin::Nio(DEC),
            "decode",
            "(Ljava/nio/ByteBuffer;)Ljava/nio/CharBuffer;",
            linker,
        )?),
        W::Drop,
        W::I32Const(1),
        W::Return,
    ]);
    exceptions::close_catch(code);
    let coding = linker.exception(Builtin::IoException(exceptions::io::Class::CharacterCoding));
    code.extend([
        W::LocalTee(1),
        W::RefTestNonNull(HeapType::Concrete(coding)),
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(())
}
