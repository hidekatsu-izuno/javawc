//! Servlet context messages use the container diagnostic stream.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{Import, TEXT_LINE},
        bytecode::{
            arrays::ARRAY_HEAP,
            classes::OBJECT,
            concat::word,
            documents::{field, virtual_call},
            exceptions::{Builtin, PAYLOAD},
            link::{CONSTRUCTOR, Linker},
            print_stream, writers,
        },
    },
};

use super::{CONTEXT, Class, GET_STRING, LOG_THROWABLE, SET_STRING, emit::virtual_method};

const DIAGNOSTICS: i32 = 2;

pub(super) fn servlet<R: Read + Seek>(
    class: u32,
    with_throwable: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let context = virtual_method(class, Class::Generic, "getServletContext", CONTEXT, linker)?;
    let name = virtual_method(class, Class::Generic, "getServletName", GET_STRING, linker)?;
    code.extend([
        W::LocalGet(0),
        W::Call(context),
        W::LocalGet(0),
        W::Call(name),
        W::Call(word(": ", linker)),
        W::LocalGet(1),
        W::Call(linker.concatenate_strings(3)),
    ]);
    let descriptor = if with_throwable {
        code.push(W::LocalGet(2));
        LOG_THROWABLE
    } else {
        SET_STRING
    };
    code.push(W::Call(virtual_method(
        class,
        Class::Context,
        "log",
        descriptor,
        linker,
    )?));
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    with_throwable: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let string = linker.runtime_string();
    code.extend([
        W::I32Const(DIAGNOSTICS),
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::Ref(RefType::ARRAYREF))),
        W::RefNull(ARRAY_HEAP),
        W::Else,
    ]);
    field(string, 0, 1, code);
    code.extend([
        W::RefCastNullable(ARRAY_HEAP),
        W::End,
        W::I32Const(TEXT_LINE),
        W::Call(linker.import(Import::PrintText)),
    ]);
    if !with_throwable {
        return Ok(Vec::new());
    }
    let writer = Builtin::Writer(writers::Class::PrintWriter);
    let writer_class = linker.builtin_instance(writer);
    let stream_class = linker.builtin_instance(Builtin::PrintStream);
    let init = linker
        .construct(
            OBJECT,
            &MethodRef {
                class: writer.name().into(),
                name: CONSTRUCTOR.into(),
                descriptor: "(Ljava/io/OutputStream;Z)V".into(),
            },
            writer_class,
            writer_class,
        )?
        .context("Servlet log PrintWriter constructor")?;
    let trace = virtual_call(
        Builtin::Throwable,
        "printStackTrace",
        "(Ljava/io/PrintWriter;)V",
        linker,
    )?;
    let flush = virtual_call(writer, "flush", "()V", linker)?;
    code.extend([
        W::LocalGet(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::StructNewDefault(writer_class),
        W::LocalTee(3),
    ]);
    print_stream::console(stream_class, DIAGNOSTICS, linker.classes.target_release(), code);
    code.extend([
        W::I32Const(1),
        W::Call(init),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(trace),
        W::LocalGet(3),
        W::Call(flush),
    ]);
    Ok(vec![PAYLOAD])
}
