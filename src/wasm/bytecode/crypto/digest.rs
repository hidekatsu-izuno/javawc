//! Java MessageDigestSpi dispatch for application-defined digest implementations.

use super::*;
use crate::{
    java::classfile::{MethodRef, PROTECTED},
    wasm::bytecode::{concat::word, exceptions::throw_new_with_message},
};

use super::Op as CryptoOp;
const PROVIDER: Builtin = Builtin::Crypto(MessageDigestSpi);
const DIGEST: Builtin = Builtin::Crypto(MessageDigest);
const BUFFER: Builtin = Builtin::Nio(nio::Class::ByteBuffer);
const ARRAY: &str = "([BII)V";
const INTO: &str = "([BII)I";
const BYTES: &str = "()[B";
const NIO: &str = "(Ljava/nio/ByteBuffer;)V";

#[derive(Clone, Copy)]
pub(super) enum Op {
    SpiInit,
    Init,
    Abstract,
    Length,
    Buffer,
    Into,
}

impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (MessageDigestSpi, "<init>", "()V") => Self::SpiInit,
        (MessageDigest, "<init>", "(Ljava/lang/String;)V") => Self::Init,
        (MessageDigestSpi, "engineUpdate", "(B)V" | ARRAY) => Self::Abstract,
        (MessageDigestSpi, "engineDigest", BYTES) => Self::Abstract,
        (MessageDigestSpi, "engineReset", "()V") => Self::Abstract,
        (MessageDigestSpi, "engineGetDigestLength", "()I") => Self::Length,
        (MessageDigestSpi, "engineUpdate", NIO) => Self::Buffer,
        (MessageDigestSpi, "engineDigest", INTO) => Self::Into,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::SpiInit => PUBLIC,
            Self::Abstract => PROTECTED | ABSTRACT,
            _ => PROTECTED,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::SpiInit => {}
            Self::Init => set_field(class, 1, [W::LocalGet(1)], code),
            Self::Abstract => code.push(W::Unreachable),
            Self::Length => code.push(W::I32Const(0)),
            Self::Buffer => return buffer(class, linker, code),
            Self::Into => return output(class, linker, code),
        }
        Ok(vec![])
    }
}

pub(super) fn dispatch<R: Read + Seek>(
    operation: CryptoOp,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let target = match operation {
        CryptoOp::UpdateByte => ("engineUpdate", "(B)V"),
        CryptoOp::UpdateArray(_) => ("engineUpdate", ARRAY),
        CryptoOp::UpdateBuffer => ("engineUpdate", NIO),
        CryptoOp::Finish(false) => ("engineDigest", BYTES),
        CryptoOp::Finish(true) => ("digest", BYTES),
        CryptoOp::FinishInto => ("engineDigest", INTO),
        CryptoOp::Length => ("engineGetDigestLength", "()I"),
        CryptoOp::Reset => ("engineReset", "()V"),
        _ => return Ok(()),
    };
    let bytes = linker.classes.load("[B")?;
    field(class, 0, 0, code);
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    match operation {
        CryptoOp::UpdateArray(true) | CryptoOp::FinishInto => {
            let input = matches!(operation, CryptoOp::UpdateArray(_));
            bounds(bytes, input, linker, code);
            code.extend((0..4).map(W::LocalGet));
        }
        CryptoOp::UpdateArray(false) => {
            nonnull(1, linker, code);
            code.extend([W::LocalGet(0), W::LocalGet(1), W::I32Const(0)]);
            array_length(1, bytes, code);
        }
        CryptoOp::UpdateBuffer => {
            nonnull(1, linker, code);
            code.extend([W::LocalGet(0), W::LocalGet(1)]);
        }
        CryptoOp::Finish(true) => {
            code.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(virtual_call(DIGEST, "update", "([B)V", linker)?),
                W::LocalGet(0),
            ]);
        }
        CryptoOp::UpdateByte => code.extend([W::LocalGet(0), W::LocalGet(1)]),
        _ => code.push(W::LocalGet(0)),
    }
    let call = if matches!(operation, CryptoOp::Finish(true)) {
        virtual_call(DIGEST, target.0, target.1, linker)?
    } else {
        engine_call(class, target.0, target.1, linker)?
    };
    code.extend([W::Call(call), W::Return, W::End]);
    Ok(())
}

fn engine_call<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let reference = MethodRef {
        class: PROVIDER.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.virtual_call(class, &reference, false)?.0)
}

fn bounds<R: Read + Seek>(
    bytes: u32,
    input: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    let message = if input {
        "No input buffer given"
    } else {
        "No output buffer given"
    };
    fail(Builtin::IllegalArgumentException, message, linker, code);
    code.push(W::End);
    array_length(1, bytes, code);
    code.extend([
        W::LocalGet(2),
        W::I32Sub,
        W::LocalGet(3),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    let message = if input {
        "Input buffer too short"
    } else {
        "Output buffer too small for specified offset and length"
    };
    fail(Builtin::IllegalArgumentException, message, linker, code);
    code.push(W::End);
}

fn output<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bytes = linker.classes.load("[B")?;
    let engine = engine_call(class, "engineDigest", BYTES, linker)?;
    code.extend([W::LocalGet(0), W::Call(engine), W::LocalSet(4)]);
    array_length(4, bytes, code);
    code.extend([
        W::LocalTee(5),
        W::LocalGet(3),
        W::I32GtS,
        W::If(BlockType::Empty),
    ]);
    fail(
        Builtin::Crypto(DigestException),
        "partial digests not returned",
        linker,
        code,
    );
    code.push(W::End);
    array_length(1, bytes, code);
    code.extend([
        W::LocalGet(2),
        W::I32Sub,
        W::LocalGet(5),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    fail(
        Builtin::Crypto(DigestException),
        "insufficient space in the output buffer to store the digest",
        linker,
        code,
    );
    code.push(W::End);
    let copy = super::super::instant::static_call(
        class,
        Builtin::System,
        "arraycopy",
        "(Ljava/lang/Object;ILjava/lang/Object;II)V",
        linker,
    )?;
    code.extend([
        W::LocalGet(4),
        W::I32Const(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(5),
        W::Call(copy),
        W::LocalGet(5),
    ]);
    Ok(vec![PAYLOAD, ValType::I32])
}

fn buffer<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let layout = Layout::load(linker)?;
    let bytes = linker.classes.load("[B")?;
    let update = engine_call(class, "engineUpdate", ARRAY, linker)?;
    let has_array = virtual_call(BUFFER, "hasArray", "()Z", linker)?;
    let get = virtual_call(BUFFER, "get", "([BII)Ljava/nio/ByteBuffer;", linker)?;
    let (remaining, capacity, chunk, array) = (2, 3, 4, 5);
    nonnull(1, linker, code);
    layout.remaining(1, code);
    code.extend([
        W::LocalTee(remaining),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    code.extend([
        W::LocalGet(1),
        W::Call(has_array),
        W::If(BlockType::Empty),
        W::LocalGet(0),
    ]);
    layout.positioned_contents(1, code);
    code.extend([W::LocalGet(remaining), W::Call(update)]);
    layout.set(1, nio::POSITION, code, |code| {
        layout.get(1, nio::LIMIT, code)
    });
    code.extend([
        W::Return,
        W::End,
        W::LocalGet(remaining),
        W::I32Const(4096),
        W::LocalGet(remaining),
        W::I32Const(4096),
        W::I32LtS,
        W::Select,
        W::LocalTee(capacity),
        W::ArrayNewDefault(bytes),
        W::LocalSet(array),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(remaining),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(remaining),
        W::LocalGet(capacity),
        W::LocalGet(remaining),
        W::LocalGet(capacity),
        W::I32LtS,
        W::Select,
        W::LocalSet(chunk),
        W::LocalGet(1),
        W::LocalGet(array),
        W::I32Const(0),
        W::LocalGet(chunk),
        W::Call(get),
        W::Drop,
        W::LocalGet(0),
        W::LocalGet(array),
        W::I32Const(0),
        W::LocalGet(chunk),
        W::Call(update),
        W::LocalGet(remaining),
        W::LocalGet(chunk),
        W::I32Sub,
        W::LocalSet(remaining),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![ValType::I32, ValType::I32, ValType::I32, PAYLOAD])
}

fn fail<R: Read + Seek>(
    error: Builtin,
    text: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let error = linker.exception(error);
    throw_new_with_message(error, W::Call(word(text, linker)), code);
}
