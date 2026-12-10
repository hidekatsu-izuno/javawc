//! Gather and scatter JSSE plaintext around one native engine transfer.

use super::{
    Builtin, Class, Linker, PAYLOAD, Read, Result, Seek, ValType, W, cast, fail_if, instance, nio,
    nonnull_with,
};
use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::crypto as jca,
        bytecode::{collections, documents::virtual_call},
    },
};
use wasm_encoder::BlockType;

pub(super) const SINGLE: &str =
    "(Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;)Ljavax/net/ssl/SSLEngineResult;";
pub(super) const WRAP_ALL: &str =
    "([Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;)Ljavax/net/ssl/SSLEngineResult;";
pub(super) const WRAP_RANGE: &str =
    "([Ljava/nio/ByteBuffer;IILjava/nio/ByteBuffer;)Ljavax/net/ssl/SSLEngineResult;";
pub(super) const UNWRAP_ALL: &str =
    "(Ljava/nio/ByteBuffer;[Ljava/nio/ByteBuffer;)Ljavax/net/ssl/SSLEngineResult;";
pub(super) const UNWRAP_RANGE: &str =
    "(Ljava/nio/ByteBuffer;[Ljava/nio/ByteBuffer;II)Ljavax/net/ssl/SSLEngineResult;";

const BYTE_BUFFER: Builtin = Builtin::Nio(nio::Class::ByteBuffer);
const ENGINE: Builtin = Builtin::Crypto(Class::SslEngine);
const SEEN_CLASS: Builtin = Builtin::Collections(collections::Class::IdentityHashMap);
const BUFFER: u32 = 5;
const STAGING: u32 = 6;
const RESULT: u32 = 7;
const END: u32 = 8;
const INDEX: u32 = 9;
const TOTAL: u32 = 10;
const COUNT: u32 = 11;
const COPIED: u32 = 12;
const SEEN: u32 = 13;
const BEFORE: u32 = 14;

pub(super) fn convenience<R: Read + Seek>(
    wrap: bool,
    single: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[Ljava/nio/ByteBuffer;")?;
    code.push(W::LocalGet(0));
    if !wrap {
        code.push(W::LocalGet(1));
    }
    let buffer = if wrap { 1 } else { 2 };
    if single {
        code.extend([
            W::LocalGet(buffer),
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: 1,
            },
            W::I32Const(0),
            W::I32Const(1),
        ]);
    } else {
        nonnull_with(buffer, Builtin::NullPointerException, linker, code);
        code.extend([
            W::LocalGet(buffer),
            W::I32Const(0),
            W::LocalGet(buffer),
            cast(array),
            W::ArrayLen,
        ]);
    }
    if wrap {
        code.push(W::LocalGet(2));
    }
    let (name, descriptor) = if wrap {
        ("wrap", WRAP_RANGE)
    } else {
        ("unwrap", UNWRAP_RANGE)
    };
    code.push(W::Call(virtual_call(ENGINE, name, descriptor, linker)?));
    Ok(())
}

pub(super) fn transfer<R: Read + Seek>(
    class: u32,
    wrap: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[Ljava/nio/ByteBuffer;")?;
    let buffer = nio::Layout::load(linker)?;
    let [buffers, offset, length, fixed] = if wrap { [1, 2, 3, 4] } else { [2, 3, 4, 1] };
    nonnull_with(buffers, Builtin::IllegalArgumentException, linker, code);
    nonnull_with(fixed, Builtin::IllegalArgumentException, linker, code);
    code.extend([
        W::LocalGet(offset),
        W::LocalGet(buffers),
        cast(array),
        W::ArrayLen,
        W::I32GtU,
        W::LocalGet(length),
        W::LocalGet(buffers),
        cast(array),
        W::ArrayLen,
        W::LocalGet(offset),
        W::I32Sub,
        W::I32GtU,
        W::I32Or,
    ]);
    fail_if(Builtin::IndexOutOfBoundsException, linker, code);
    if wrap {
        buffer.require_writable(fixed, linker, code);
    }
    code.extend([
        W::LocalGet(offset),
        W::LocalGet(length),
        W::I32Add,
        W::LocalSet(END),
    ]);
    let scalar = virtual_call(ENGINE, if wrap { "wrap" } else { "unwrap" }, SINGLE, linker)?;

    // Keep the common one-buffer overload on the direct native transfer path.
    code.extend([
        W::LocalGet(length),
        W::I32Const(1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
    ]);
    if !wrap {
        code.push(W::LocalGet(fixed));
    }
    code.extend([
        W::LocalGet(buffers),
        cast(array),
        W::LocalGet(offset),
        W::ArrayGet(array),
    ]);
    if wrap {
        code.push(W::LocalGet(fixed));
    }
    code.extend([W::Call(scalar), W::Return, W::End]);

    open_buffers(array, buffers, offset, code);
    nonnull_with(BUFFER, Builtin::IllegalArgumentException, linker, code);
    code.extend([W::LocalGet(BUFFER), W::LocalGet(fixed), W::RefEq]);
    fail_if(Builtin::IllegalArgumentException, linker, code);
    if !wrap {
        buffer.require_writable(BUFFER, linker, code);
    }
    buffer.remaining(BUFFER, code);
    code.push(W::LocalSet(COUNT));
    if wrap {
        code.extend([
            W::LocalGet(BEFORE),
            W::LocalGet(COUNT),
            W::I32Add,
            W::LocalSet(BEFORE),
        ]);
    }
    code.extend([
        W::I32Const(jca::APPLICATION_SIZE),
        W::LocalGet(TOTAL),
        W::I32Sub,
    ]);
    code.push(W::LocalSet(COPIED));
    minimum(COUNT, COPIED, code);
    code.extend([W::LocalGet(TOTAL), W::I32Add, W::LocalSet(TOTAL)]);
    close_buffers(code);

    let allocate = MethodRef {
        class: BYTE_BUFFER.name().into(),
        name: "allocate".into(),
        descriptor: "(I)Ljava/nio/ByteBuffer;".into(),
    };
    code.extend([
        W::LocalGet(TOTAL),
        W::Call(linker.call(class, &allocate, false)?),
        W::LocalSet(STAGING),
    ]);
    if wrap {
        let seen = linker.builtin_instance(SEEN_CLASS);
        let init = linker
            .construct(
                class,
                &MethodRef {
                    class: SEEN_CLASS.name().into(),
                    name: "<init>".into(),
                    descriptor: "()V".into(),
                },
                seen,
                seen,
            )?
            .expect("IdentityHashMap constructor");
        code.extend([
            W::Call(linker.initialize(seen)),
            W::StructNewDefault(seen),
            W::LocalTee(SEEN),
            W::Call(init),
            W::I32Const(0),
            W::LocalSet(COPIED),
        ]);
        copy_buffers(array, buffers, offset, buffer, true, linker, code)?;
        buffer.set(STAGING, nio::LIMIT, code, |code| {
            code.push(W::LocalGet(COPIED))
        });
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(if wrap { STAGING } else { fixed }),
        W::LocalGet(if wrap { fixed } else { STAGING }),
        W::Call(scalar),
        W::LocalSet(RESULT),
    ]);
    let result = instance(Class::EngineResult, linker);
    super::field(result, if wrap { 2 } else { 3 }, RESULT, code);
    code.extend([W::LocalSet(TOTAL), W::I32Const(0), W::LocalSet(COPIED)]);
    if wrap {
        open_buffers(array, buffers, offset, code);
        portion(buffer, code);
        buffer.set(BUFFER, nio::POSITION, code, |code| {
            buffer.get(BUFFER, nio::POSITION, code);
            code.extend([W::LocalGet(COUNT), W::I32Add]);
        });
        advance_copied(code);
        close_buffers(code);
        // JSSE counts position changes in every selected slot, including repeated references.
        open_buffers(array, buffers, offset, code);
        code.push(W::LocalGet(BEFORE));
        buffer.remaining(BUFFER, code);
        code.extend([W::I32Sub, W::LocalSet(BEFORE)]);
        close_buffers(code);
        code.extend([
            W::LocalGet(RESULT),
            cast(result),
            W::LocalGet(BEFORE),
            W::StructSet {
                struct_type_index: result,
                field_index: 2,
            },
        ]);
    } else {
        copy_buffers(array, buffers, offset, buffer, false, linker, code)?;
        code.extend([W::LocalGet(COPIED), W::LocalGet(TOTAL), W::I32Ne]);
        fail_if(Builtin::Crypto(Class::SslException), linker, code);
    }
    code.push(W::LocalGet(RESULT));
    let mut locals = vec![PAYLOAD; 3];
    locals.extend([ValType::I32; 5]);
    if wrap {
        locals.extend([PAYLOAD, ValType::I32]);
    }
    Ok(locals)
}

fn open_buffers(array: u32, buffers: u32, offset: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(offset),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(END),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(buffers),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(BUFFER),
    ]);
}

fn close_buffers(code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

fn minimum(first: u32, second: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(first),
        W::LocalGet(second),
        W::LocalGet(first),
        W::LocalGet(second),
        W::I32LtU,
        W::Select,
    ]);
}

fn portion(buffer: nio::Layout, code: &mut Vec<W<'static>>) {
    buffer.remaining(BUFFER, code);
    code.extend([
        W::LocalTee(COUNT),
        W::LocalGet(TOTAL),
        W::LocalGet(COPIED),
        W::I32Sub,
        W::LocalGet(COUNT),
        W::LocalGet(TOTAL),
        W::LocalGet(COPIED),
        W::I32Sub,
        W::I32LtU,
        W::Select,
        W::LocalSet(COUNT),
    ]);
}

fn advance_copied(code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(COPIED),
        W::LocalGet(COUNT),
        W::I32Add,
        W::LocalSet(COPIED),
    ]);
}

fn copy_buffers<R: Read + Seek>(
    array: u32,
    buffers: u32,
    offset: u32,
    buffer: nio::Layout,
    gather: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let name = if gather { "get" } else { "put" };
    let copy = virtual_call(BYTE_BUFFER, name, "([BII)Ljava/nio/ByteBuffer;", linker)?;
    open_buffers(array, buffers, offset, code);
    if gather {
        let insert = virtual_call(
            SEEN_CLASS,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            linker,
        )?;
        code.extend([
            W::LocalGet(SEEN),
            W::LocalGet(BUFFER),
            W::LocalGet(BUFFER),
            W::Call(insert),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
    }
    portion(buffer, code);
    code.extend([
        W::LocalGet(COUNT),
        W::I32Eqz,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(BUFFER),
    ]);
    if gather {
        code.push(W::Call(virtual_call(
            BYTE_BUFFER,
            "duplicate",
            "()Ljava/nio/ByteBuffer;",
            linker,
        )?));
    }
    buffer.contents(STAGING, code);
    code.extend([
        W::LocalGet(COPIED),
        W::LocalGet(COUNT),
        W::Call(copy),
        W::Drop,
        W::End,
    ]);
    advance_copied(code);
    if gather {
        code.push(W::End);
    }
    close_buffers(code);
    Ok(())
}
