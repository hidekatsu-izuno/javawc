//! Hoist array checks out of a complete, straight-line compound update loop.
use super::*;
use crate::java::classfile::Number;

pub(super) fn emit(
    ops: &[(usize, Op)],
    signature: &Signature,
    array: Option<Component>,
    locals: &mut Locals,
    loops: &mut Vec<usize>,
    code: &mut Instructions,
) {
    use Op::*;
    use Value::{Int, Ref};

    let [Ref(dst), Ref(src), Int] = signature.params.as_slice() else {
        return;
    };
    let Some(Component::Primitive(kind)) = array else {
        return;
    };
    if dst != src || !matches!(kind, b'I' | b'J' | b'F' | b'D') {
        return;
    }
    // Require the exact loop. In particular neither parameter can be
    // reassigned and there are no calls, alternate entries or early exits.
    let [
        (_, Constant(Number::Int(0))),
        (_, Store(Int, 3)),
        (head, Load(Int, 3)),
        (_, Load(Int, 2)),
        (
            _,
            Branch {
                target,
                comparison:
                    Comparison::Int {
                        instruction: W::I32GeS,
                        unary: false,
                    },
            },
        ),
        (_, Load(Ref(_), 0)),
        (_, Load(Int, 3)),
        (
            _,
            Duplicate {
                width: 2,
                beneath: 0,
            },
        ),
        (
            _,
            ArrayAccess {
                element: Element::Primitive(a),
                write: false,
            },
        ),
        (_, Load(Ref(_), 1)),
        (_, Load(Int, 3)),
        (
            _,
            ArrayAccess {
                element: Element::Primitive(b),
                write: false,
            },
        ),
        (_, Numeric { instructions, .. }),
        (
            _,
            ArrayAccess {
                element: Element::Primitive(c),
                write: true,
            },
        ),
        (_, Increment(3, 1)),
        (_, Jump(back)),
        (exit, Return(None)),
    ] = ops
    else {
        return;
    };
    if back != head || target != exit || *a != kind || a != b || b != c {
        return;
    }
    let [op] = instructions.as_slice() else {
        return;
    };
    if !matches!(
        (kind, op),
        (
            b'I',
            W::I32Add | W::I32Mul | W::I32Sub | W::I32And | W::I32Or | W::I32Xor
        ) | (
            b'J',
            W::I64Add | W::I64Mul | W::I64Sub | W::I64And | W::I64Or | W::I64Xor
        ) | (b'F', W::F32Add | W::F32Mul | W::F32Sub | W::F32Div)
            | (b'D', W::F64Add | W::F64Mul | W::F64Sub | W::F64Div)
    ) {
        return;
    }

    let i = locals.index(Location::Java(3), Int);
    let cast = || W::RefCastNonNull(HeapType::Concrete(*dst));
    // Failed guards re-enter the original loop at i=0. In particular a
    // short second array must allow earlier stores to the first array.
    code.extend([
        W::LocalGet(2),
        W::I32Const(0),
        W::I32LeS,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::Block(BlockType::Empty),
    ]);
    for param in [0, 1] {
        code.extend([
            W::LocalGet(param),
            W::RefTestNonNull(HeapType::Concrete(*dst)),
            W::I32Eqz,
            W::BrIf(0),
            W::LocalGet(param),
            cast(),
            W::ArrayLen,
            W::LocalGet(2),
            W::I32LtU,
            W::BrIf(0),
        ]);
    }
    code.extend([W::I32Const(0), W::LocalSet(i), W::Loop(BlockType::Empty)]);
    loops.push(code.len());
    code.extend([W::LocalGet(0), cast(), W::LocalGet(i)]);
    for param in [0, 1] {
        code.extend([
            W::LocalGet(param),
            cast(),
            W::LocalGet(i),
            W::ArrayGet(*dst),
        ]);
    }
    code.extend([
        op.clone(),
        W::ArraySet(*dst),
        W::LocalGet(i),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(i),
        W::LocalGet(2),
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::Return,
        W::End,
    ]);
}
