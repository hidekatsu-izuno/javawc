//! Operations and attributes share the descriptor cache. Keep the Java
//! representation so changes are visible via getMBeanInfo().
use super::*;
use crate::wasm::{archive_runtime::Import, bytecode::instant::static_call};
pub(super) const DESC: u32 = 4;
pub(super) const RESULT: u32 = 5;
pub(super) const LIMIT: u32 = 6;
pub(super) const TEMP: u32 = 7;
const DESCRIPTOR: Builtin = jmx(Jmx::Descriptor);
pub(super) const READ: &str = "()Ljavax/management/Descriptor;";
const STAMP: &str = "lastUpdatedTimeStamp";

pub(super) fn get<R: Read + Seek>(
    key: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(DESC),
        W::Call(word(key, l)),
        W::Call(virtual_call(
            DESCRIPTOR,
            "getFieldValue",
            "(Ljava/lang/String;)Ljava/lang/Object;",
            l,
        )?),
    ]);
    Ok(())
}
pub(super) fn text<R: Read + Seek>(
    key: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    get(key, l, c)?;
    let ty = l.classes.load_builtin(Builtin::String);
    l.checked_cast(ty, TEMP, c);
    Ok(())
}
fn publish<R: Read + Seek>(
    class: u32,
    kind: Option<&str>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, INFO, 0, c);
    c.extend([
        W::LocalGet(DESC),
        kind.map_or(NULL, |key| W::Call(word(key, l))),
        W::Call(virtual_call(
            API,
            "setDescriptor",
            "(Ljavax/management/Descriptor;Ljava/lang/String;)V",
            l,
        )?),
    ]);
    Ok(())
}
pub(super) fn limit<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, INFO, 0, c);
    c.extend([
        W::Call(virtual_call(API, "getMBeanDescriptor", READ, l)?),
        W::LocalSet(TEMP),
    ]);
    get("currencyTimeLimit", l, c)?;
    c.extend([
        W::LocalTee(LIMIT),
        W::RefIsNull,
        W::LocalGet(TEMP),
        W::RefIsNull,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(TEMP),
        W::Call(word("currencyTimeLimit", l)),
        W::Call(virtual_call(
            DESCRIPTOR,
            "getFieldValue",
            "(Ljava/lang/String;)Ljava/lang/Object;",
            l,
        )?),
        W::LocalSet(LIMIT),
        W::End,
        W::LocalGet(LIMIT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(LIMIT),
        W::Call(l.object_to_string()?),
        W::LocalSet(LIMIT),
        W::End,
    ]);
    Ok(())
}
pub(super) fn enabled<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(LIMIT),
        W::RefIsNull,
        W::I32Eqz,
        W::Call(word("-1", l)),
        W::LocalGet(LIMIT),
        W::Call(l.string_equals()),
        W::I32Eqz,
        W::I32And,
    ]);
}
pub(super) fn resolve<R: Read + Seek>(
    class: u32,
    period: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    limit(class, l, c)?;
    let parse = static_call(
        class,
        Builtin::Wrapper(Primitive::Long),
        "parseLong",
        "(Ljava/lang/String;)J",
        l,
    )?;
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(LIMIT),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(LIMIT),
        W::Call(parse),
        W::I64Const(1000),
        W::I64Mul,
        W::LocalTee(period),
        W::I64Const(0),
        W::I64GtS,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Call(l.import(Import::SystemTime)),
    ]);
    get(STAMP, l, c)?;
    c.extend([
        W::LocalTee(TEMP),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I64)),
        W::I64Const(0),
        W::Else,
        W::LocalGet(TEMP),
        W::Call(l.object_to_string()?),
        W::Call(parse),
        W::End,
        W::LocalGet(period),
        W::I64Add,
        W::I64LtS,
        W::Else,
        W::LocalGet(period),
        W::I64Eqz,
        W::End,
        W::If(BlockType::Empty),
    ]);
    get("value", l, c)?;
    c.extend([W::LocalSet(RESULT), W::Else]);
    for key in [STAMP, "value"] {
        c.extend([
            W::LocalGet(DESC),
            W::Call(word(key, l)),
            W::Call(virtual_call(
                DESCRIPTOR,
                "removeField",
                "(Ljava/lang/String;)V",
                l,
            )?),
        ]);
    }
    publish(class, None, l, c)?;
    c.extend([W::End, W::End]);
    Ok(())
}
pub(super) fn store<R: Read + Seek>(
    class: u32,
    kind: &str,
    always: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let set = virtual_call(
        DESCRIPTOR,
        "setField",
        "(Ljava/lang/String;Ljava/lang/Object;)V",
        l,
    )?;
    if !always {
        enabled(l, c);
        c.push(W::If(BlockType::Empty));
    }
    c.extend([
        W::LocalGet(DESC),
        W::Call(word("value", l)),
        W::LocalGet(RESULT),
        W::Call(set),
    ]);
    if always {
        enabled(l, c);
        c.push(W::If(BlockType::Empty));
    }
    c.extend([
        W::LocalGet(DESC),
        W::Call(word(STAMP, l)),
        W::I32Const(0),
        W::Call(l.import(Import::SystemTime)),
        W::Call(static_call(
            class,
            Builtin::String,
            "valueOf",
            "(J)Ljava/lang/String;",
            l,
        )?),
        W::Call(set),
    ]);
    if always {
        c.push(W::End);
    }
    publish(class, Some(kind), l, c)?;
    if !always {
        c.push(W::End);
    }
    Ok(())
}
