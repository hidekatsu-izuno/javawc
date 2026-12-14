use super::*;
use crate::{java::classfile::MethodRef, wasm::bytecode::collections::Class as C};
use anyhow::Context;

const PROPERTIES: Builtin = Builtin::Collections(C::Properties);
const MAP: Builtin = Builtin::Collections(C::Map);
const SET: &str = "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Object;";
const GET: &str = "(Ljava/lang/String;)Ljava/lang/String;";
pub(super) const PARAMETERS: u32 = 3;
pub(super) const EXPLICIT: u32 = 4;

fn properties<R: Read + Seek>(
    class: u32,
    local: u32,
    defaults: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let ty = linker.builtin_instance(PROPERTIES);
    let ctor = linker
        .construct(
            class,
            &MethodRef {
                class: PROPERTIES.name().into(),
                name: "<init>".into(),
                descriptor: if defaults {
                    "(Ljava/util/Properties;)V"
                } else {
                    "()V"
                }
                .into(),
            },
            ty,
            ty,
        )?
        .context("missing Properties constructor")?;
    code.extend([W::StructNewDefault(ty), W::LocalTee(local)]);
    if defaults {
        code.push(W::LocalGet(local - 1));
    }
    code.push(W::Call(ctor));
    Ok(())
}

pub(super) fn remember<R: Read + Seek>(
    class: u32,
    local: u32,
    slot: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, slot, 0, code);
    code.extend([W::LocalTee(local), W::RefIsNull, W::If(BlockType::Empty)]);
    properties(class, local, false, linker, code)?;
    set(class, slot, 0, local, code);
    code.extend([
        W::End,
        W::LocalGet(local),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(virtual_call(
            MAP,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            linker,
        )?),
        W::Drop,
    ]);
    Ok(())
}

pub(super) fn parameter<R: Read + Seek>(
    class: u32,
    factory: bool,
    write: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    if write {
        super::super::nonnull_with(2, ARGUMENT, linker, code);
        remember(class, 3, PARAMETERS, linker, code)?;
    } else {
        field(class, PARAMETERS, 0, code);
        code.extend([
            W::LocalTee(2),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            NONE,
            W::Else,
            W::LocalGet(2),
            W::LocalGet(1),
            W::Call(virtual_call(
                MAP,
                "get",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                linker,
            )?),
            W::End,
        ]);
        if factory {
            code.extend([W::LocalTee(2), W::RefIsNull]);
            reject(ARGUMENT, linker, code);
            code.push(W::LocalGet(2));
        }
    }
    Ok(vec![PAYLOAD])
}

pub(super) fn output<R: Read + Seek>(
    class: u32,
    write: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if write {
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::Call(linker.import(Import::XmlOptionsNew)),
            store(class, OPTIONS),
            W::LocalGet(0),
            cast(class),
            NONE,
            store(class, EXPLICIT),
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
            W::LocalGet(1),
            W::Call(virtual_call(
                PROPERTIES,
                "propertyNames",
                "()Ljava/util/Enumeration;",
                linker,
            )?),
            W::LocalSet(2),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(2),
            W::Call(virtual_call(
                Builtin::Collections(C::Enumeration),
                "hasMoreElements",
                "()Z",
                linker,
            )?),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(0),
            W::LocalGet(2),
            W::Call(virtual_call(
                Builtin::Collections(C::Enumeration),
                "nextElement",
                "()Ljava/lang/Object;",
                linker,
            )?),
            W::LocalTee(3),
            W::LocalGet(1),
            W::LocalGet(3),
            W::Call(virtual_call(PROPERTIES, "getProperty", GET, linker)?),
            W::Call(virtual_call(
                Builtin::Document(Transformer),
                "setOutputProperty",
                "(Ljava/lang/String;Ljava/lang/String;)V",
                linker,
            )?),
            W::Br(0),
            W::End,
            W::End,
        ]);
    } else {
        properties(class, 1, false, linker, code)?;
        let put = virtual_call(PROPERTIES, "setProperty", SET, linker)?;
        for (k, v) in [
            ("method", "xml"),
            ("encoding", "UTF-8"),
            ("version", "1.0"),
            ("indent", "no"),
            ("standalone", "no"),
            ("omit-xml-declaration", "no"),
            ("media-type", "text/xml"),
        ] {
            code.extend([
                W::LocalGet(1),
                literal(k, linker),
                literal(v, linker),
                W::Call(put),
                W::Drop,
            ]);
        }
        properties(class, 2, true, linker, code)?;
        field(class, EXPLICIT, 0, code);
        code.extend([
            W::LocalTee(1),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(2),
            W::LocalGet(1),
            W::Call(virtual_call(MAP, "putAll", "(Ljava/util/Map;)V", linker)?),
            W::End,
            W::LocalGet(2),
        ]);
    }
    Ok(vec![PAYLOAD; 2])
}
