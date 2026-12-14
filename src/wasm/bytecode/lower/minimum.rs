//! Replace a private sorted copy observed only at index zero with a scan.
use super::*;
use crate::java::classfile::Number;

pub(super) fn emit<R: Read + Seek>(
    instructions: &[(usize, Op)],
    signature: &Signature,
    locals: &mut Locals,
    link: &mut Linker<R>,
    code: &mut Instructions,
) {
    use Op::*;
    use Value::{Int, Long, Ref};

    let [Ref(array)] = signature.params.as_slice() else {
        return;
    };
    let Some(component @ Component::Primitive(kind @ (b'I' | b'J' | b'B' | b'S' | b'C'))) =
        link.classes.component(*array)
    else {
        return;
    };
    let [
        (_, Load(Ref(_), 0)),
        (
            _,
            Call {
                kind: CallKind::Virtual,
                interface: false,
                method: clone,
                ..
            },
        ),
        (
            _,
            Cast {
                class, test: false, ..
            },
        ),
        (_, Store(Ref(_), 1)),
        (_, Load(Ref(_), 1)),
        (
            _,
            Call {
                kind: CallKind::Static,
                interface: false,
                method: sort,
                ..
            },
        ),
        (_, Load(Ref(_), 1)),
        (_, Constant(Number::Int(0))),
        (
            _,
            ArrayAccess {
                element: Element::Primitive(load),
                write: false,
            },
        ),
        (_, Return(Some(result))),
    ] = instructions
    else {
        return;
    };
    if *load != kind
        || *result != component.kind()
        || signature.result != Some(*result)
        || clone.class != link.classes.name(*array)
        || *class != clone.class
        || clone.name != "clone"
        || clone.descriptor != "()Ljava/lang/Object;"
        || sort.class != "java/util/Arrays"
        || sort.name != "sort"
        || sort.descriptor != format!("({class})V")
    {
        return;
    }
    let index = locals.index(Location::Temporary(0), Int);
    let best = locals.index(Location::Temporary(1), *result);
    let candidate = locals.index(Location::Temporary(2), *result);
    let cast = || W::RefCastNonNull(HeapType::Concrete(*array));

    // Retain the original bytecode for null, empty, and shared inputs. The
    // initial read is separate so the loop performs exactly n-1 comparisons.
    code.extend([
        W::Block(BlockType::Empty),
        W::Call(link.single_threaded_scan()),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(*array)),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(0),
        cast(),
        W::ArrayLen,
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(0),
        cast(),
        W::I32Const(0),
        component.get(*array),
        W::LocalSet(best),
        W::I32Const(1),
        W::LocalSet(index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(0),
        cast(),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(0),
        cast(),
        W::LocalGet(index),
        component.get(*array),
        W::LocalTee(candidate),
        W::LocalGet(best),
        W::LocalGet(candidate),
        W::LocalGet(best),
        if *result == Long {
            W::I64LtS
        } else {
            W::I32LtS
        },
        W::Select,
        W::LocalSet(best),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(best),
        W::Return,
        W::End,
    ]);
}
