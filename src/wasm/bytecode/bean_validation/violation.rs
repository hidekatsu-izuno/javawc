//! ConstraintViolationException derives the message from the input iteration
//! order before taking a mutable snapshot of the caller's set.
use super::*;
use crate::java::classfile::MethodRef;

pub(super) const SET: u32 = super::super::exceptions::THROWABLE_FIELDS.len() as u32;

pub(super) fn init<R: Read + Seek>(
    explicit: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let arg = if explicit { 2 } else { 1 };
    let copy = arg + 1;
    let parent = l.classes.load_builtin(ERROR);
    let init = MethodRef {
        class: ERROR.name().into(),
        name: "<init>".into(),
        descriptor: "(Ljava/lang/String;)V".into(),
    };
    c.push(W::LocalGet(0));
    if explicit {
        c.push(W::LocalGet(1));
    } else {
        message(class, l, c)?;
    }
    c.push(W::Call(
        l.construct(class, &init, parent, class)?
            .expect("ValidationException(String)"),
    ));
    let (set, constructor) =
        collections::constructor(class, J(C::HashSet), "(Ljava/util/Collection;)V", l)?;
    c.extend([
        W::LocalGet(arg),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::StructNewDefault(set),
        W::LocalTee(copy),
        W::LocalGet(arg),
        W::Call(constructor),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(copy),
        W::StructSet {
            struct_type_index: class,
            field_index: SET,
        },
        W::End,
    ]);
    Ok(if explicit {
        vec![PAYLOAD]
    } else {
        vec![PAYLOAD; 3]
    })
}

fn message<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    const BUILDER: u32 = 2;
    const ITER: u32 = 3;
    const ITEM: u32 = 4;
    let (builder, init) = collections::constructor(class, Builtin::StringBuilder, "()V", l)?;
    let append = virtual_call(
        Builtin::StringBuilder,
        "append",
        "(Ljava/lang/Object;)Ljava/lang/StringBuilder;",
        l,
    )?;
    let next = virtual_call(J(C::Iterator), "hasNext", "()Z", l)?;
    c.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::StructNewDefault(builder),
        W::LocalTee(BUILDER),
        W::Call(init),
        W::LocalGet(1),
        W::Call(virtual_call(
            J(C::Set),
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        W::LocalSet(ITER),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(ITER),
        W::Call(next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITER),
        W::Call(virtual_call(J(C::Iterator), "next", OBJECT, l)?),
        W::LocalTee(ITEM),
        W::RefIsNull,
        W::If(EMPTY),
        W::LocalGet(BUILDER),
        W::Call(concat::word("null", l)),
        W::Call(append),
        W::Drop,
        W::Else,
        W::LocalGet(BUILDER),
        W::LocalGet(ITEM),
        W::Call(virtual_call(
            B(Violation),
            "getPropertyPath",
            "()Ljakarta/validation/Path;",
            l,
        )?),
        W::Call(append),
        W::Call(concat::word(": ", l)),
        W::Call(append),
        W::LocalGet(ITEM),
        W::Call(virtual_call(B(Violation), "getMessage", STRING, l)?),
        W::Call(append),
        W::Drop,
        W::End,
        W::LocalGet(ITER),
        W::Call(next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(BUILDER),
        W::Call(concat::word(", ", l)),
        W::Call(append),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(BUILDER),
        W::Call(virtual_call(Builtin::StringBuilder, "toString", STRING, l)?),
        W::End,
    ]);
    Ok(())
}

// Violations compare root, leaf and rejected value by identity. In particular,
// validation must never call application equals/hashCode on an invalid bean.
// Compare path components directly so two map keys with the same rendering
// can still identify different elements.
pub(super) fn equality<R: Read + Seek>(
    class: u32,
    hash: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let failure = l.classes.builtin(class) == Some(B(Failure));
    let (references, values, numbers): (&[u32], &[u32], &[u32]) = if failure {
        (&[0, 2, 6], &[3, 4, 5], &[7])
    } else {
        (&[], &[0, 1, 3, 4, 5, 6], &[7, 8])
    };
    if hash {
        let hash = static_call(
            class,
            Builtin::Objects,
            "hashCode",
            "(Ljava/lang/Object;)I",
            l,
        )?;
        c.push(W::I32Const(1));
        for &slot in numbers.iter().chain(values) {
            c.extend([W::I32Const(31), W::I32Mul]);
            field(class, slot, 0, c);
            if !numbers.contains(&slot) {
                c.push(W::Call(hash));
            }
            c.push(W::I32Add);
        }
    } else {
        let equal = static_call(
            class,
            Builtin::Objects,
            "equals",
            "(Ljava/lang/Object;Ljava/lang/Object;)Z",
            l,
        )?;
        c.extend([W::Block(EMPTY), W::LocalGet(1)]);
        l.type_test(class, c);
        c.extend([W::I32Eqz, W::BrIf(0)]);
        for &slot in numbers.iter().chain(references).chain(values) {
            field(class, slot, 0, c);
            field(class, slot, 1, c);
            c.push(if numbers.contains(&slot) {
                W::I32Eq
            } else if references.contains(&slot) {
                W::RefEq
            } else {
                W::Call(equal)
            });
            c.extend([W::I32Eqz, W::BrIf(0)]);
        }
        c.extend([W::I32Const(1), W::Return, W::End, W::I32Const(0)]);
    }
    Ok(())
}
