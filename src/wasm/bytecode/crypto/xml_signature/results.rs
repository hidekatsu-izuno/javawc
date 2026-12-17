//! Guest-visible results of a DOM signature operation.
use super::*;
use crate::{java::classfile::MethodRef, wasm::bytecode::boxing::Primitive};
use W::*;

pub(super) fn trace<R: Read + Seek>(
    class: u32,
    descriptor: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let target = MethodRef {
        class: "java/lang/Throwable".into(),
        name: "printStackTrace".into(),
        descriptor: descriptor.into(),
    };
    c.push(LocalGet(0));
    if descriptor != "()V" {
        c.push(LocalGet(1));
    }
    c.push(Call(l.special_call(class, &target, false)?.0));
    Ok(vec![])
}

pub(super) fn stream<R: Read + Seek>(
    class: u32,
    which: i32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (ty, init) = collections::constructor(class, Builtin::ByteArrayInputStream, "([B)V", l)?;
    native(class, c);
    c.push(I32Const(which));
    array_template("[B", l, c)?;
    c.extend([
        Call(l.import(Import::XmlDsigValue)),
        LocalTee(1),
        RefIsNull,
        If(BlockType::Empty),
        NONE,
        Return,
        End,
        StructNewDefault(ty),
        LocalTee(2),
        LocalGet(1),
        Call(init),
        LocalGet(2),
    ]);
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn operation<R: Read + Seek>(
    operation: i32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let boolean = Builtin::Wrapper(Primitive::Boolean);
    let yes = l.object_constant(boolean, "TRUE");
    c.extend([
        Call(l.initialize(yes.owner)),
        GlobalGet(yes.index),
        LocalGet(1),
        literal("javax.xml.crypto.dsig.cacheReference", l),
        Call(virtual_call(
            Builtin::Crypto(XmlContext),
            "getProperty",
            "(Ljava/lang/String;)Ljava/lang/Object;",
            l,
        )?),
        Call(virtual_call(boolean, "equals", "(Ljava/lang/Object;)Z", l)?),
        I32Const(31),
        I32Shl,
        I32Const(operation),
        I32Or,
    ]);
    Ok(())
}
