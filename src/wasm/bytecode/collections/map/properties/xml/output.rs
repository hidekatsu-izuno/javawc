//! Deliver encoded XML through the application's virtual OutputStream methods.

use super::*;

const LEGACY_UTF8: i32 = 1;
const LEGACY_ASCII: i32 = 2;
const WRITER_BUFFER: i32 = 8192;
const UTF8_BUFFER: i32 = 16387;

pub(super) const LOCALS: &[ValType] = &[
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
];

pub(super) fn write<R: Read + Seek>(
    class: u32,
    bytes: u32,
    data: u32,
    label: u32,
    failure: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let buffer = failure + 1;
    let offset = buffer + 1;
    let length = buffer + 2;
    let count = buffer + 3;
    let mode = buffer + 4;
    let legacy = linker.classes.target_release() == 8;
    let flush = virtual_call(Builtin::OutputStream, "flush", "()V", linker)?;
    if legacy {
        legacy_mode(label, linker, code)?;
        code.push(W::LocalSet(mode));
    }
    code.extend([
        W::LocalGet(data),
        cast(bytes),
        W::ArrayLen,
        W::LocalSet(length),
    ]);
    exceptions::open_catch(code);
    if legacy {
        code.extend([
            W::LocalGet(mode),
            W::I32Const(LEGACY_ASCII),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        let scalar = virtual_call(Builtin::OutputStream, "write", "(I)V", linker)?;
        begin_write_loop(offset, length, code);
        code.extend([
            W::LocalGet(1),
            W::LocalGet(data),
            cast(bytes),
            W::LocalGet(offset),
            W::ArrayGetU(bytes),
            W::Call(scalar),
            W::LocalGet(offset),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(offset),
            W::Br(0),
            W::End,
            W::End,
            W::Else,
            W::LocalGet(mode),
            W::I32Const(LEGACY_UTF8),
            W::I32Eq,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(UTF8_BUFFER),
            W::Else,
            W::I32Const(WRITER_BUFFER),
            W::End,
        ]);
    } else {
        code.push(W::I32Const(WRITER_BUFFER));
    }
    let copy = linker.call(
        class,
        &MethodRef {
            class: Builtin::System.name().into(),
            name: "arraycopy".into(),
            descriptor: "(Ljava/lang/Object;ILjava/lang/Object;II)V".into(),
        },
        false,
    )?;
    let slice = virtual_call(Builtin::OutputStream, "write", "([BII)V", linker)?;
    code.extend([W::ArrayNewDefault(bytes), W::LocalSet(buffer)]);
    begin_write_loop(offset, length, code);
    code.extend([
        W::LocalGet(length),
        W::LocalGet(offset),
        W::I32Sub,
        W::LocalSet(count),
        W::LocalGet(count),
        W::LocalGet(buffer),
        cast(bytes),
        W::ArrayLen,
        W::I32GtU,
        W::If(BlockType::Empty),
        W::LocalGet(buffer),
        cast(bytes),
        W::ArrayLen,
        W::LocalSet(count),
        W::End,
        W::LocalGet(data),
        W::LocalGet(offset),
        W::LocalGet(buffer),
        W::I32Const(0),
        W::LocalGet(count),
        W::Call(copy),
        W::LocalGet(1),
        W::LocalGet(buffer),
        W::I32Const(0),
        W::LocalGet(count),
        W::Call(slice),
        W::LocalGet(offset),
        W::LocalGet(count),
        W::I32Add,
        W::LocalSet(offset),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if legacy {
        code.push(W::End);
    }
    code.extend([W::LocalGet(1), W::Call(flush)]);
    if legacy {
        code.extend([
            W::LocalGet(mode),
            W::I32Const(LEGACY_UTF8),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::Call(flush),
            W::End,
        ]);
    }
    code.push(W::Return);
    exceptions::close_catch(code);
    code.push(W::LocalSet(failure));
    wrap_failure(class, failure, buffer, legacy, linker, code)
}

fn begin_write_loop(offset: u32, length: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(offset),
        W::LocalGet(length),
        W::I32GeU,
        W::BrIf(1),
    ]);
}

fn legacy_mode<R: Read + Seek>(
    label: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let insensitive = virtual_call(
        Builtin::String,
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        linker,
    )?;
    let exact = linker.string_equals();
    code.push(W::Block(BlockType::Result(ValType::I32)));
    for (name, compare, mode) in [
        ("UTF-8", insensitive, LEGACY_UTF8),
        ("US-ASCII", exact, LEGACY_ASCII),
        ("ASCII", exact, LEGACY_ASCII),
        ("WINDOWS-1250", exact, LEGACY_ASCII),
    ] {
        code.extend([
            W::LocalGet(label),
            W::Call(concat::word(name, linker)),
            W::Call(compare),
            W::If(BlockType::Empty),
            W::I32Const(mode),
            W::Br(1),
            W::End,
        ]);
    }
    code.extend([W::I32Const(0), W::End]);
    Ok(())
}

fn wrap_failure<R: Read + Seek>(
    class: u32,
    failure: u32,
    detail: u32,
    legacy: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let io = linker.exception(Builtin::IOException);
    if legacy {
        let exception = linker.exception(Builtin::Exception);
        code.extend([
            W::LocalGet(failure),
            W::RefTestNonNull(HeapType::Concrete(exception)),
            W::If(BlockType::Empty),
            W::LocalGet(failure),
            W::RefTestNonNull(HeapType::Concrete(io)),
            W::If(BlockType::Empty),
        ]);
        let (sax, init) = constructor(
            class,
            Builtin::Document(documents::Class::SaxError),
            "(Ljava/lang/Exception;)V",
            linker,
        )?;
        code.extend([
            W::StructNewDefault(sax),
            W::LocalTee(detail),
            W::LocalGet(failure),
            W::Call(init),
            W::LocalGet(detail),
            W::LocalSet(failure),
            W::End,
        ]);
    } else {
        code.extend([
            W::LocalGet(failure),
            W::RefTestNonNull(HeapType::Concrete(io)),
            W::If(BlockType::Empty),
        ]);
    }
    let middle = Builtin::Document(if legacy {
        documents::Class::TransformError
    } else {
        documents::Class::XmlInternalStreamError
    });
    let text = virtual_call(Builtin::Exception, "toString", STRING, linker)?;
    let middle = linker.exception(middle);
    for class in [middle, io] {
        code.extend([W::LocalGet(failure), W::Call(text), W::LocalSet(detail)]);
        if legacy && class == middle {
            // TransformerException adds a nullable SourceLocator after
            // Throwable's fields. The XML writer has no source position.
            const NONE: W<'static> = W::RefNull(crate::wasm::bytecode::link::NULL_REF);
            code.extend([
                W::LocalGet(failure),
                NONE,
                W::LocalGet(detail),
                W::I32Const(exceptions::CAUSE_LOCKED),
                NONE,
                NONE,
                W::StructNew(class),
            ]);
        } else {
            code.extend(exceptions::new_throwable(
                class,
                W::LocalGet(failure),
                W::LocalGet(detail),
                true,
            ));
        }
        code.push(W::LocalSet(failure));
    }
    code.extend([W::End, W::LocalGet(failure), W::Throw(exceptions::TAG)]);
    Ok(())
}
