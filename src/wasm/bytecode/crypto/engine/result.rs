//! Public SSLEngineResult value construction and formatting.

use super::{Builtin, Class, HANDSHAKE, Linker, Read, Result, Seek, W, field, literal, set_field};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{documents::virtual_call, exceptions},
};
use wasm_encoder::{BlockType, ValType};

pub(super) const STATUS: &str = "()Ljavax/net/ssl/SSLEngineResult$Status;";
pub(super) const INIT: &str =
    "(Ljavax/net/ssl/SSLEngineResult$Status;Ljavax/net/ssl/SSLEngineResult$HandshakeStatus;II)V";
pub(super) const INIT_SEQUENCE: &str =
    "(Ljavax/net/ssl/SSLEngineResult$Status;Ljavax/net/ssl/SSLEngineResult$HandshakeStatus;IIJ)V";
pub(super) const SEQUENCE: u32 = 4;

pub(in crate::wasm::bytecode::crypto) const FIELDS: &[ValType] = &[
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I64,
];

pub(super) fn construct<R: Read + Seek>(
    class: u32,
    has_sequence: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Or,
        W::LocalGet(3),
        W::I32Const(0),
        W::I32LtS,
        W::I32Or,
        W::LocalGet(4),
        W::I32Const(0),
        W::I32LtS,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        literal("Invalid Parameter(s)", linker),
        code,
    );
    code.push(W::End);
    let ordinal = virtual_call(Builtin::Enum, "ordinal", "()I", linker)?;
    for (field, value) in [(0, 1), (1, 2)] {
        set_field(class, field, [W::LocalGet(value), W::Call(ordinal)], code);
    }
    set_field(class, 2, [W::LocalGet(3)], code);
    set_field(class, 3, [W::LocalGet(4)], code);
    set_field(
        class,
        SEQUENCE,
        [if has_sequence {
            W::LocalGet(5)
        } else {
            W::I64Const(-1)
        }],
        code,
    );
    Ok(())
}

pub(super) fn text<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let result = Builtin::Crypto(Class::EngineResult);
    let name = virtual_call(Builtin::Enum, "name", "()Ljava/lang/String;", linker)?;
    let integer = linker.call(
        class,
        &MethodRef {
            class: "java/lang/String".into(),
            name: "valueOf".into(),
            descriptor: "(I)Ljava/lang/String;".into(),
        },
        false,
    )?;
    let sequence = linker.call(
        class,
        &MethodRef {
            class: "java/lang/Long".into(),
            name: "toUnsignedString".into(),
            descriptor: "(J)Ljava/lang/String;".into(),
        },
        false,
    )?;
    code.extend([
        literal("Status = ", linker),
        W::LocalGet(0),
        W::Call(virtual_call(result, "getStatus", STATUS, linker)?),
        W::Call(name),
        literal(" HandshakeStatus = ", linker),
        W::LocalGet(0),
        W::Call(virtual_call(
            result,
            "getHandshakeStatus",
            HANDSHAKE,
            linker,
        )?),
        W::Call(name),
        literal("\nbytesConsumed = ", linker),
    ]);
    field(class, 2, 0, code);
    code.extend([W::Call(integer), literal(" bytesProduced = ", linker)]);
    field(class, 3, 0, code);
    code.push(W::Call(integer));
    field(class, SEQUENCE, 0, code);
    code.extend([
        W::I64Const(-1),
        W::I64Eq,
        W::If(BlockType::Result(super::PAYLOAD)),
        literal("", linker),
        W::Else,
        literal(" sequenceNumber = ", linker),
    ]);
    field(class, SEQUENCE, 0, code);
    code.extend([
        W::Call(sequence),
        W::Call(linker.concatenate_strings(2)),
        W::End,
        W::Call(linker.concatenate_strings(9)),
    ]);
    Ok(())
}
