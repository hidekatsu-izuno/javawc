//! Values and defensive notification metadata used by the broadcaster.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::Import,
        bytecode::{
            beans,
            concat::word,
            documents::{cast, field},
            exceptions::Builtin,
            instant::static_call,
            link::Linker,
        },
    },
};

use super::{MESSAGE, SEQUENCE, SERIAL_SOURCE, STRING, TIME, TYPE, TYPES, array_or_empty, set};

const EVENT: Builtin = Builtin::Beans(beans::Class::EventObject);

pub(super) fn initialize<R: Read + Seek>(
    class: u32,
    explicit_time: bool,
    explicit_text: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let base = linker.classes.load_builtin(EVENT);
    let event = linker
        .construct(
            class,
            &MethodRef {
                class: EVENT.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/lang/Object;)V".into(),
            },
            base,
            class,
        )?
        .context("EventObject source constructor")?;
    code.extend([W::LocalGet(0), W::LocalGet(2), W::Call(event)]);
    set(0, class, SERIAL_SOURCE, W::LocalGet(2), code);
    set(0, class, TYPE, W::LocalGet(1), code);
    set(0, class, SEQUENCE, W::LocalGet(3), code);
    code.extend([W::LocalGet(0), cast(class)]);
    if explicit_time {
        code.push(W::LocalGet(4));
    } else {
        code.extend([W::I32Const(0), W::Call(linker.import(Import::SystemTime))]);
    }
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: TIME,
    });
    let message = if explicit_text {
        W::LocalGet(4 + u32::from(explicit_time))
    } else {
        W::Call(word("", linker))
    };
    set(0, class, MESSAGE, message, code);
    Ok(())
}

pub(super) fn info<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    set(0, class, 0, W::LocalGet(2), code);
    set(0, class, 1, W::LocalGet(3), code);
    let types = linker.classes.load("[Ljava/lang/String;")?;
    code.extend([W::LocalGet(0), cast(class)]);
    array_or_empty(1, types, true, linker, code);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: TYPES,
    });
    Ok(Vec::new())
}

pub(super) fn text<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (base, _) = linker.special_call(
        class,
        &MethodRef {
            class: EVENT.name().into(),
            name: "toString".into(),
            descriptor: STRING.into(),
        },
        false,
    )?;
    let stringify = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(Ljava/lang/Object;)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::Call(base),
        W::Call(word("[type=", linker)),
    ]);
    field(class, TYPE, 0, code);
    code.extend([W::Call(stringify), W::Call(word("][message=", linker))]);
    field(class, MESSAGE, 0, code);
    code.extend([
        W::Call(stringify),
        W::Call(word("]", linker)),
        W::Call(linker.concatenate_strings(6)),
    ]);
    Ok(Vec::new())
}

pub(super) fn server_text<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (base, _) = l.special_call(
        class,
        &MethodRef {
            class: "javax/management/Notification".into(),
            name: "toString".into(),
            descriptor: STRING.into(),
        },
        false,
    )?;
    c.extend([
        W::LocalGet(0),
        W::Call(base),
        W::Call(word("[mbeanName=", l)),
    ]);
    field(class, 7, 0, c);
    c.extend([
        W::Call(static_call(
            class,
            Builtin::String,
            "valueOf",
            "(Ljava/lang/Object;)Ljava/lang/String;",
            l,
        )?),
        W::Call(word("]", l)),
        W::Call(l.concatenate_strings(4)),
    ]);
    Ok(())
}
