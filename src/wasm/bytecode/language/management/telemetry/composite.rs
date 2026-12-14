//! Snapshot propagators once and forward in order. Field names are distinct,
//! but repeated delegates must still receive each inject and extract call.
use super::trace::{EXTRACT, INJECT, call};
use super::*;
use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::documents::cast;
use collections::Class as Collection;
const LIST: Builtin = Builtin::Collections(Collection::ArrayList);
const SET: Builtin = Builtin::Collections(Collection::LinkedHashSet);
const ITERABLE: Builtin = Builtin::Collections(Collection::Iterable);
const ITER: Builtin = Builtin::Collections(Collection::Iterator);
const ITERATOR: &str = "()Ljava/util/Iterator;";
const SIZE: &str = "()I";

pub(super) fn create<R: Read + Seek>(
    class: u32,
    array: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(0, l, c);
    let (list, init) = collections::constructor(class, LIST, "()V", l)?;
    c.extend([
        W::StructNewDefault(list),
        W::LocalTee(1),
        W::Call(init),
        W::LocalGet(0),
    ]);
    if array {
        c.push(W::Call(l.call(
            class,
            &MethodRef {
                class: "java/util/Arrays".into(),
                name: "asList".into(),
                descriptor: "([Ljava/lang/Object;)Ljava/util/List;".into(),
            },
            false,
        )?));
    }
    c.extend([
        W::Call(virtual_call(ITERABLE, "iterator", ITERATOR, l)?),
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", l)?),
        W::Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
        W::Call(virtual_call(LIST, "size", SIZE, l)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    singleton(NoopPropagator, l, c);
    let objects = l.classes.load("[Ljava/lang/Object;")?;
    let (set, init) = collections::constructor(class, SET, "()V", l)?;
    c.extend([
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(virtual_call(LIST, "toArray", "()[Ljava/lang/Object;", l)?),
        W::LocalTee(1),
        cast(objects),
        W::ArrayLen,
        W::I32Const(1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        cast(objects),
        W::I32Const(0),
        W::ArrayGet(objects),
        W::Return,
        W::End,
        W::StructNewDefault(set),
        W::LocalTee(2),
        W::Call(init),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
        W::LocalGet(1),
        cast(objects),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(2),
        W::LocalGet(1),
        cast(objects),
        W::LocalGet(3),
        W::ArrayGet(objects),
        call(Propagator, "fields", "()Ljava/util/Collection;", l)?,
        W::Call(virtual_call(SET, "addAll", "(Ljava/util/Collection;)Z", l)?),
        W::Drop,
        W::LocalGet(3),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(3),
        W::Br(0),
        W::End,
        W::End,
    ]);
    let (_, copy) = collections::constructor(class, LIST, "(Ljava/util/Collection;)V", l)?;
    c.extend([
        W::LocalGet(1),
        W::StructNewDefault(list),
        W::LocalTee(1),
        W::LocalGet(2),
        W::Call(copy),
        W::LocalGet(1),
        W::Call(l.call(
            class,
            &MethodRef {
                class: "java/util/Collections".into(),
                name: "unmodifiableList".into(),
                descriptor: "(Ljava/util/List;)Ljava/util/List;".into(),
            },
            false,
        )?),
        W::StructNew(l.builtin_instance(builtin(Composite))),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

pub(super) fn forward<R: Read + Seek>(
    class: u32,
    extract: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    for i in [1, 3] {
        c.extend([W::LocalGet(i), W::RefIsNull, W::If(BlockType::Empty)]);
        if extract {
            if i == 1 {
                singleton(ContextImpl, l, c);
            } else {
                c.push(W::LocalGet(1));
            }
        }
        c.extend([W::Return, W::End]);
    }
    let objects = l.classes.load("[Ljava/lang/Object;")?;
    field(class, 0, 0, c);
    c.extend([
        W::LocalSet(4),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(5),
        W::LocalGet(4),
        cast(objects),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(4),
        cast(objects),
        W::LocalGet(5),
        W::ArrayGet(objects),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
    ]);
    if extract {
        c.extend([call(Propagator, "extract", EXTRACT, l)?, W::LocalSet(1)]);
    } else {
        c.push(call(Propagator, "inject", INJECT, l)?);
    }
    c.extend([
        W::LocalGet(5),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(5),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if extract {
        c.push(W::LocalGet(1));
    }
    Ok(vec![PAYLOAD, ValType::I32])
}
