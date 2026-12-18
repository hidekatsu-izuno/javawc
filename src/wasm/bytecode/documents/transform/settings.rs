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
    if factory {
        access::attribute(class, write, linker, code);
    }
    if write {
        super::super::nonnull_with(2, ARGUMENT, linker, code);
        if !factory {
            field(class, SHEET, 0, code);
            code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
            let send = linker.import(Import::XmlStylesheetParameter);
            let boolean = Builtin::Wrapper(crate::wasm::bytecode::boxing::Primitive::Boolean);
            for (kind, ty) in [(1, Builtin::Number), (2, boolean)] {
                let id = linker.classes.load_builtin(ty);
                code.extend([
                    W::LocalGet(2),
                    W::RefTestNonNull(HeapType::Concrete(id)),
                    W::If(BlockType::Empty),
                ]);
                field(class, SHEET, 0, code);
                code.push(W::RefAsNonNull);
                chars(1, false, linker, code)?;
                code.extend([
                    W::I32Const(kind),
                    W::RefNull(crate::wasm::bytecode::arrays::ARRAY_HEAP),
                    W::LocalGet(2),
                ]);
                if kind == 1 {
                    code.push(W::Call(virtual_call(ty, "doubleValue", "()D", linker)?));
                } else {
                    code.extend([
                        W::Call(virtual_call(ty, "booleanValue", "()Z", linker)?),
                        W::F64ConvertI32S,
                    ]);
                }
                code.extend([W::Call(send), W::Else]);
            }
            field(class, SHEET, 0, code);
            code.push(W::RefAsNonNull);
            chars(1, false, linker, code)?;
            code.extend([
                W::I32Const(0),
                W::LocalGet(2),
                W::Call(linker.object_to_string()?),
                W::LocalSet(3),
            ]);
            chars(3, false, linker, code)?;
            code.extend([
                W::F64Const(0.0.into()),
                W::Call(send),
                W::End,
                W::End,
                W::End,
            ]);
        }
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
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            cast(class),
        ]);
        field(class, SHEET, 0, code);
        code.extend([
            W::I32Const(0),
            W::Call(linker.import(Import::XmlStylesheetOptions)),
            store(class, OPTIONS),
            W::LocalGet(0),
            cast(class),
            NONE,
            store(class, EXPLICIT),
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
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(virtual_call(
                Builtin::Collections(C::Enumeration),
                "nextElement",
                "()Ljava/lang/Object;",
                linker,
            )?),
            W::LocalTee(3),
            // propertyNames includes inherited defaults. Only explicit
            // entries override settings on the current Transformer.
            W::Call(virtual_call(
                MAP,
                "containsKey",
                "(Ljava/lang/Object;)Z",
                linker,
            )?),
            W::I32Eqz,
            W::BrIf(0),
            W::LocalGet(0),
            W::LocalGet(3),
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
        let get = virtual_call(
            Builtin::Document(Transformer),
            "getOutputProperty",
            "(Ljava/lang/String;)Ljava/lang/String;",
            linker,
        )?;
        field(class, SHEET, 0, code);
        code.extend([
            W::Call(linker.import(Import::XmlStylesheetOutputMask)),
            W::LocalSet(3),
        ]);
        // Defaults stay visible when a caller removes an explicit entry
        // from the detached Properties returned by getOutputProperties.
        for (key, value) in [
            ("method", "xml"),
            ("encoding", "UTF-8"),
            ("version", "1.0"),
            ("indent", "no"),
            ("standalone", "no"),
            ("omit-xml-declaration", "no"),
            ("media-type", "text/xml"),
        ] {
            code.extend([W::LocalGet(1), literal(key, linker)]);
            if matches!(key, "method" | "media-type") {
                code.extend([
                    literal(
                        if key == "method" {
                            "text"
                        } else {
                            "text/plain"
                        },
                        linker,
                    ),
                    literal(value, linker),
                    W::LocalGet(3),
                    W::I32Const(tr::TEXT_DEFAULTS),
                    W::I32And,
                    W::TypedSelect(PAYLOAD),
                ]);
            } else {
                code.push(literal(value, linker));
            }
            code.extend([W::Call(put), W::Drop]);
        }
        properties(class, 2, true, linker, code)?;
        for (i, key) in tr::OUTPUT_KEYS.into_iter().enumerate() {
            code.extend([
                W::LocalGet(3),
                W::I32Const(1 << i),
                W::I32And,
                W::If(BlockType::Empty),
                W::LocalGet(2),
                literal(key, linker),
                W::LocalGet(0),
                literal(key, linker),
                W::Call(get),
                W::Call(put),
                W::Drop,
                W::End,
            ]);
        }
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
    if write {
        Ok(vec![PAYLOAD; 2])
    } else {
        Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
    }
}
