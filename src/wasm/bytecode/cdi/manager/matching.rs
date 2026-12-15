//! BeanContainer matching operates on caller-supplied sets, independently
//! of deployment discovery and without creating contextual instances.
use super::*;
use crate::wasm::bytecode::{classes::OBJECT, documents::nonnull_with};

const CURSOR: u32 = 5;
const INNER: u32 = 6;
const ITEM: u32 = 7;
const KIND: u32 = 8;
const IMPLICIT: u32 = 9;
const EXPLICIT: u32 = 10;
const MATCHED: u32 = 11;

fn start<R: Read + Seek>(
    source: u32,
    cursor: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let set = Builtin::by_name("java/util/Set").unwrap();
    let iter = Builtin::by_name("java/util/Iterator").unwrap();
    c.extend([
        W::LocalGet(source),
        W::Call(virtual_call(set, "iterator", ITER, l)?),
        W::LocalSet(cursor),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(cursor),
        W::Call(virtual_call(iter, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    Ok(())
}

fn next<R: Read + Seek>(cursor: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let iter = Builtin::by_name("java/util/Iterator").unwrap();
    c.extend([
        W::LocalGet(cursor),
        W::Call(virtual_call(iter, "next", GET, l)?),
    ]);
    Ok(())
}

fn reject_mismatch(c: &mut Vec<W<'static>>) {
    c.extend([W::I32Eqz, W::If(E), W::I32Const(0), W::Return, W::End]);
}

pub(super) fn emit<R: Read + Seek>(
    event: bool,
    delegate: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    for arg in 1..=4 {
        nonnull_with(arg, Builtin::IllegalArgumentException, l, c);
    }
    let annotation = Builtin::Annotation(crate::wasm::bytecode::annotation::Class::Annotation);
    let kind = virtual_call(annotation, "annotationType", "()Ljava/lang/Class;", l)?;
    let mut mirror = |name| -> Result<u32> {
        let ty = l.classes.load(name)?;
        Ok(l.class_mirror(ty).1)
    };
    let any = mirror("jakarta/enterprise/inject/Any")?;
    let default = mirror("jakarta/enterprise/inject/Default")?;
    let named = mirror("jakarta/inject/Named")?;
    // Validate both sets even when their types cannot match. Events gain
    // Default only from an empty set. Beans also gain it with only Any/Named.
    c.extend([W::I32Const(1), W::LocalSet(IMPLICIT)]);
    for source in [2, 4] {
        start(source, CURSOR, l, c)?;
        next(CURSOR, l, c)?;
        c.extend([
            W::Call(kind),
            W::LocalTee(KIND),
            W::Call(l.cdi_annotation_roles()),
            W::I32Const(injection::kinds::mask("isQualifier").unwrap()),
            W::I32And,
            W::I32Eqz,
            W::If(E),
        ]);
        throw(Builtin::IllegalArgumentException, l, c);
        c.push(W::End);
        if source == 2 {
            c.extend([
                W::LocalGet(EXPLICIT),
                W::LocalGet(KIND),
                W::Call(default),
                W::RefEq,
                W::I32Or,
                W::LocalSet(EXPLICIT),
            ]);
            if event || delegate {
                c.push(W::I32Const(0));
            } else {
                c.extend([
                    W::LocalGet(IMPLICIT),
                    W::LocalGet(KIND),
                    W::Call(any),
                    W::RefEq,
                    W::LocalGet(KIND),
                    W::Call(named),
                    W::RefEq,
                    W::I32Or,
                    W::I32And,
                ]);
            }
            c.push(W::LocalSet(IMPLICIT));
        }
        c.extend([W::Br(0), W::End, W::End]);
    }
    let matches = l.cdi_matching_types();
    if event {
        c.extend([
            W::LocalGet(1),
            W::LocalGet(3),
            W::I32Const(1),
            W::Call(matches),
        ]);
        reject_mismatch(c);
    } else {
        // Object is always an exposed bean type. Do not infer other parents
        // from a restricted bean type set.
        c.extend([
            W::LocalGet(3),
            W::Call(l.class_mirror(OBJECT).1),
            W::RefEq,
            W::I32Eqz,
            W::If(E),
        ]);
        start(1, CURSOR, l, c)?;
        next(CURSOR, l, c)?;
        c.extend([
            W::LocalGet(3),
            W::I32Const(0),
            W::Call(matches),
            W::LocalTee(MATCHED),
            W::BrIf(1),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(MATCHED),
        ]);
        reject_mismatch(c);
        c.push(W::End);
        let set = Builtin::by_name("java/util/Set").unwrap();
        c.extend([
            W::LocalGet(4),
            W::Call(virtual_call(set, "isEmpty", "()Z", l)?),
            W::If(E),
            W::LocalGet(IMPLICIT),
            W::LocalGet(EXPLICIT),
            W::I32Or,
            W::Return,
            W::End,
        ]);
    }
    start(4, CURSOR, l, c)?;
    next(CURSOR, l, c)?;
    c.extend([
        W::LocalTee(ITEM),
        W::Call(kind),
        W::LocalTee(KIND),
        W::Call(any),
        W::RefEq,
        // resolveDecorators receives explicit qualifiers, with no implicit Any.
        W::I32Const(i32::from(!delegate)),
        W::I32And,
        W::LocalGet(KIND),
        W::Call(default),
        W::RefEq,
        W::LocalGet(IMPLICIT),
        W::I32And,
        W::I32Or,
        W::BrIf(0),
        W::I32Const(0),
        W::LocalSet(MATCHED),
    ]);
    start(2, INNER, l, c)?;
    c.extend([W::LocalGet(0), W::LocalGet(ITEM)]);
    next(INNER, l, c)?;
    c.extend([
        spi::call(spi::Class::BeanManager, "areQualifiersEquivalent", l)?,
        W::LocalTee(MATCHED),
        W::BrIf(1),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(MATCHED),
    ]);
    reject_mismatch(c);
    c.extend([W::Br(0), W::End, W::End, W::I32Const(1)]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, I, I, I])
}
