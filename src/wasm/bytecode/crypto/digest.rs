//! Java MessageDigestSpi dispatch for application-defined digest implementations.

use super::*;
use crate::{
    java::classfile::{MethodRef, PROTECTED},
    wasm::bytecode::{concat::word, exceptions::throw_new_with_message},
};

use super::Op as CryptoOp;
use crate::wasm::bytecode::{link::NULL_REF, security_domain::Class as Security};
const PROVIDER_API: Builtin = Builtin::SecurityDomain(Security::Provider);
const PROVIDER_SLOT: u32 = 3;
const ACTIVE: u32 = 4;
const DELEGATE: u32 = 5;
const PROVIDER: Builtin = Builtin::Crypto(MessageDigestSpi);
const DIGEST: Builtin = Builtin::Crypto(MessageDigest);
const BUFFER: Builtin = Builtin::Nio(nio::Class::ByteBuffer);
const ARRAY: &str = "([BII)V";
const INTO: &str = "([BII)I";
const BYTES: &str = "()[B";
const NIO: &str = "(Ljava/nio/ByteBuffer;)V";

#[derive(Clone, Copy)]
pub(super) enum Op {
    Open(u8),
    Provider,
    Clone(bool),
    Text,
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
        (MessageDigest, "getInstance", "(Ljava/lang/String;)Ljava/security/MessageDigest;") => Self::Open(0),
        (MessageDigest, "getInstance", "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/MessageDigest;") => Self::Open(1),
        (MessageDigest, "getInstance", "(Ljava/lang/String;Ljava/security/Provider;)Ljava/security/MessageDigest;") => Self::Open(2),
        (MessageDigest, "getProvider", "()Ljava/security/Provider;") => Self::Provider,
        (MessageDigest, "toString", STRING) => Self::Text,
        (MessageDigest | MessageDigestSpi, "clone", "()Ljava/lang/Object;") => Self::Clone(class == MessageDigest),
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
            Self::Open(_) => PUBLIC | STATIC,
            Self::Provider => PUBLIC | FINAL,
            Self::Text | Self::Clone(_) | Self::SpiInit => PUBLIC,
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
            Self::Open(mode) => return open(class, mode, linker, code),
            Self::Provider => field(class, PROVIDER_SLOT, 0, code),
            Self::Text => {
                field(class, 1, 0, code);
                code.push(W::Call(word(" Message Digest from ", linker)));
                field(class, PROVIDER_SLOT, 0, code);
                code.extend([
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(word("(no provider)", linker)),
                    W::Else,
                ]);
                field(class, PROVIDER_SLOT, 0, code);
                code.extend([
                    W::Call(virtual_call(PROVIDER_API, "getName", STRING, linker)?),
                    W::End,
                ]);
                field(class, ACTIVE, 0, code);
                code.extend([
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(word(", <in progress>\n", linker)),
                    W::Else,
                    W::Call(word(", <initialized>\n", linker)),
                    W::End,
                    W::Call(linker.concatenate_strings(4)),
                ]);
            }
            Self::Clone(digest) => {
                if digest {
                    field(class, 0, 0, code);
                    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                    native(class, code);
                    code.push(W::Call(linker.import(Import::DigestClone)));
                    for index in 1..=DELEGATE {
                        field(class, index, 0, code);
                    }
                    code.extend([
                        W::StructNew(instance(MessageDigestImpl, linker)),
                        W::Return,
                        W::End,
                    ]);
                    field(class, DELEGATE, 0, code);
                    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                    field(class, 0, 0, code);
                    for index in 1..DELEGATE {
                        field(class, index, 0, code);
                    }
                    field(class, DELEGATE, 0, code);
                    code.extend([
                        W::Call(virtual_call(
                            PROVIDER,
                            "clone",
                            "()Ljava/lang/Object;",
                            linker,
                        )?),
                        W::StructNew(instance(MessageDigestImpl, linker)),
                        W::Return,
                        W::End,
                    ]);
                }
                code.extend([W::LocalGet(0), W::Call(linker.object_clone())]);
            }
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
    if !matches!(operation, CryptoOp::Finish(true)) {
        field(class, DELEGATE, 0, code);
        code.extend([
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(0),
            W::Else,
        ]);
        field(class, DELEGATE, 0, code);
        code.push(W::End);
    }
    match operation {
        CryptoOp::UpdateArray(true) | CryptoOp::FinishInto => {
            let input = matches!(operation, CryptoOp::UpdateArray(_));
            bounds(bytes, input, linker, code);
            code.extend((1..4).map(W::LocalGet));
        }
        CryptoOp::UpdateArray(false) => {
            nonnull(1, linker, code);
            code.extend([W::LocalGet(1), W::I32Const(0)]);
            array_length(1, bytes, code);
        }
        CryptoOp::UpdateBuffer => {
            nonnull(1, linker, code);
            code.push(W::LocalGet(1));
        }
        CryptoOp::Finish(true) => {
            code.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(virtual_call(DIGEST, "update", "([B)V", linker)?),
                W::LocalGet(0),
            ]);
        }
        CryptoOp::UpdateByte => code.push(W::LocalGet(1)),
        _ => {}
    }
    let call = if matches!(operation, CryptoOp::Finish(true)) {
        virtual_call(DIGEST, target.0, target.1, linker)?
    } else {
        engine_call(class, target.0, target.1, linker)?
    };
    code.push(W::Call(call));
    progress(operation, class, code);
    code.extend([W::Return, W::End]);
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
    let update = engine_call(class, "engineUpdate", ARRAY, linker)?;
    update_buffer(update, linker, code)
}

pub(super) fn update_buffer<R: Read + Seek>(
    update: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let layout = Layout::load(linker)?;
    let bytes = linker.classes.load("[B")?;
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

pub(super) fn progress(op: CryptoOp, class: u32, c: &mut Vec<W<'static>>) {
    let active = match op {
        CryptoOp::UpdateByte | CryptoOp::UpdateArray(_) | CryptoOp::UpdateBuffer => 1,
        CryptoOp::Reset | CryptoOp::Finish(_) | CryptoOp::FinishInto => 0,
        _ => return,
    };
    set_field(class, ACTIVE, [W::I32Const(active)], c);
}

fn open<R: Read + Seek>(
    class: u32,
    mode: u8,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use W::*;
    let provider = if mode == 0 { 1 } else { 2 };
    let spi = provider + 1;
    let len = spi + 1;
    let handle = len + 1;
    nonnull(0, l, c);
    let concat = virtual_call(
        Builtin::String,
        "concat",
        "(Ljava/lang/String;)Ljava/lang/String;",
        l,
    )?;
    factory::resolve_provider(class, mode, [1, provider, spi], concat, l, c)?;
    nonnull_with(provider, Builtin::Crypto(NoAlgorithm), l, c);
    // The default lookup already resolved SUN. Avoid pulling the entire
    // reflective service constructor path into digest-only applications.
    if mode == 0 {
        c.extend([
            LocalGet(provider),
            RefTestNonNull(HeapType::Concrete(
                l.classes.load_builtin(Builtin::SecurityDomain(Security::SunProvider)),
            )),
            I32Eqz,
        ]);
        fail_if(Builtin::Crypto(NoAlgorithm), l, c);
        open_digest(0, len, handle, jca::HASH, l, c)?;
    } else {
        c.extend([
            LocalGet(provider),
            RefTestNonNull(HeapType::Concrete(
                l.classes
                    .load_builtin(Builtin::SecurityDomain(Security::SunProvider)),
            )),
            If(BlockType::Empty),
        ]);
        open_digest(0, len, handle, jca::HASH, l, c)?;
        c.extend([
            Else,
            LocalGet(provider),
            Call(word("MessageDigest", l)),
            LocalGet(0),
            Call(virtual_call(
                PROVIDER_API,
                "getService",
                "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/Provider$Service;",
                l,
            )?),
            LocalSet(spi),
        ]);
        nonnull_with(spi, Builtin::Crypto(NoAlgorithm), l, c);
        c.extend([
            LocalGet(spi),
            RefNull(NULL_REF),
            Call(virtual_call(
                Builtin::SecurityDomain(Security::ProviderService),
                "newInstance",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                l,
            )?),
            LocalTee(spi),
            RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(PROVIDER))),
            I32Eqz,
        ]);
        fail_if(Builtin::Crypto(NoAlgorithm), l, c);
        let base = l.classes.load_builtin(DIGEST);
        c.extend([
            LocalGet(spi),
            RefTestNonNull(HeapType::Concrete(base)),
            If(BlockType::Empty),
            LocalGet(spi),
            cast(base),
            LocalGet(provider),
            StructSet {
                struct_type_index: base,
                field_index: PROVIDER_SLOT,
            },
            LocalGet(spi),
            Return,
            End,
            End,
        ]);
    }
    c.extend([
        LocalGet(handle),
        LocalGet(0),
        LocalGet(len),
        LocalGet(provider),
        I32Const(0),
        LocalGet(spi),
        StructNew(instance(MessageDigestImpl, l)),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, EXTERN])
}
