//! Portable extension registrations live only during discovery. Each node
//! holds the Class mirror, optional ID, AnnotatedType, source and previous node.
use super::manager::{allocate, invoke};
use super::*;
use crate::wasm::bytecode::{NIL, Value, classes::OBJECT};

pub(in crate::wasm::bytecode) const CLASS: i32 = 0;
const ID: i32 = 1;
pub(in crate::wasm::bytecode) const TYPE: i32 = 2;
pub(in crate::wasm::bytecode) const SOURCE: i32 = 3;
pub(in crate::wasm::bytecode) const NEXT: i32 = 4;

pub(in crate::wasm::bytecode) fn slot<R: Read + Seek>(
    l: &mut Linker<R>,
    name: &'static str,
) -> u32 {
    if let Some(&global) = l.cdi_contexts.get(name) {
        return global;
    }
    let global = l.global(Value::Ref(OBJECT));
    l.cdi_contexts.insert(name, global);
    global
}

pub(in crate::wasm::bytecode) const HEAD: &str = "annotatedType.head";
pub(in crate::wasm::bytecode) const EXTENSION: &str = "annotatedType.extension";

pub(in crate::wasm::bytecode) fn read(
    array: u32,
    node: W<'static>,
    index: i32,
    c: &mut Vec<W<'static>>,
) {
    c.extend([node, cast(array), W::I32Const(index), W::ArrayGet(array)]);
}

fn search<R: Read + Seek>(
    array: u32,
    class: u32,
    id: u32,
    node: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::GlobalGet(slot(l, HEAD)),
        W::LocalSet(node),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(node),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    read(array, W::LocalGet(node), CLASS, c);
    c.extend([W::LocalGet(class), W::RefEq, W::If(E), W::LocalGet(id)]);
    read(array, W::LocalGet(node), ID, c);
    c.extend([
        invoke("java/lang/String", "equals", "(Ljava/lang/Object;)Z", l)?,
        W::BrIf(2),
        W::End,
    ]);
    read(array, W::LocalGet(node), NEXT, c);
    c.extend([W::LocalSet(node), W::Br(0), W::End, W::End]);
    Ok(())
}

pub(super) fn register<R: Read + Seek>(
    array: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::CdiSpi(spi::Class::AnnotatedType),
            "getJavaClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::LocalSet(3),
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(E),
    ]);
    search(array, 3, 2, 4, l, c)?;
    c.extend([
        W::LocalGet(4),
        W::RefIsNull,
        W::I32Eqz,
        W::If(E),
        W::Return,
        W::End,
        W::End,
        W::LocalGet(3),
        W::LocalGet(2),
        W::LocalGet(1),
        W::GlobalGet(slot(l, EXTENSION)),
        W::GlobalGet(slot(l, HEAD)),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 5,
        },
        W::GlobalSet(slot(l, HEAD)),
    ]);
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn lookup<R: Read + Seek>(
    array: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    c.extend([W::LocalGet(2), W::RefIsNull, W::I32Eqz, W::If(E)]);
    search(array, 1, 2, 3, l, c)?;
    c.extend([
        W::LocalGet(3),
        W::RefIsNull,
        W::If(E),
        NIL,
        W::Return,
        W::End,
    ]);
    read(array, W::LocalGet(3), TYPE, c);
    c.extend([W::Return, W::End, W::Block(E)]);
    // A null ID refers to the container-discovered type only.
    let query = ("java/lang/Object".to_owned(), true, Vec::new());
    for name in l.annotated_targets(vec![query])?.into_keys() {
        let target = l.classes.load(&name)?;
        c.extend([
            W::LocalGet(1),
            W::Call(l.class_mirror(target).1),
            W::RefEq,
            W::BrIf(0),
        ]);
    }
    c.extend([
        NIL,
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(l.cdi_annotated_types()),
    ]);
    Ok(vec![PAYLOAD])
}

pub(super) fn list<R: Read + Seek>(
    owner: Class,
    class: u32,
    array: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LIST: &str = "java/util/ArrayList";
    nonnull(1, l, c);
    allocate(class, LIST, 2, l, c)?;
    let add = invoke(LIST, "add", "(Ljava/lang/Object;)Z", l)?;
    c.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        NIL,
        W::Call(super::super::documents::virtual_call_from(
            class,
            B(owner),
            "getAnnotatedType",
            "(Ljava/lang/Class;Ljava/lang/String;)Ljakarta/enterprise/inject/spi/AnnotatedType;",
            l,
        )?),
        W::LocalTee(3),
        W::RefIsNull,
        W::I32Eqz,
        W::If(E),
        W::LocalGet(2),
        W::LocalGet(3),
        add.clone(),
        W::Drop,
        W::End,
        W::GlobalGet(slot(l, HEAD)),
        W::LocalSet(3),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(3),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    read(array, W::LocalGet(3), CLASS, c);
    c.extend([W::LocalGet(1), W::RefEq, W::If(E), W::LocalGet(2)]);
    read(array, W::LocalGet(3), TYPE, c);
    c.extend([add, W::Drop, W::End]);
    read(array, W::LocalGet(3), NEXT, c);
    c.extend([W::LocalSet(3), W::Br(0), W::End, W::End, W::LocalGet(2)]);
    Ok(vec![PAYLOAD; 2])
}
