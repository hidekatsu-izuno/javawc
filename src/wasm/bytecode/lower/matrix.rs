//! Match complete static square matrix accumulations. The extra path has
//! no effect until every guard succeeds and the host commits all rows.
use super::*;
use crate::java::classfile::Number;
use crate::wasm::archive_runtime::MATRIX_MIN;
use Op::*;
use Value::{Double, Int, Ref};

pub(super) fn emit<R: Read + Seek>(
    ops: &[(usize, Op)],
    signature: &Signature,
    link: &mut Linker<R>,
    locals: &mut Locals,
    measured: &mut Option<u32>,
    code: &mut Instructions,
) {
    let [Ref(a), Ref(b), Ref(c), Int] = signature.params.as_slice() else {
        return;
    };
    if a != b
        || a != c
        || signature.result.is_some()
        || !matches!(link.classes.component(*a), Some(Component::Primitive(b'D')))
        || crate::wasm::split::enabled()
        || !product(ops)
    {
        return;
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(3),
        W::I32Const(MATRIX_MIN as i32),
        W::I32LtS,
        W::BrIf(0),
        W::Call(link.single_threaded_scan()),
        W::I32Eqz,
        W::BrIf(0),
    ]);
    for param in 0..3 {
        code.extend([
            W::LocalGet(param),
            W::RefTestNonNull(HeapType::Concrete(*a)),
            W::I32Eqz,
            W::BrIf(0),
        ]);
    }
    // Inputs can share storage with each other, but not with the output.
    for param in 0..2 {
        code.extend([W::LocalGet(param), W::LocalGet(2), W::RefEq, W::BrIf(0)]);
    }
    for param in 0..3 {
        code.extend([
            W::LocalGet(param),
            W::RefCastNonNull(HeapType::Concrete(*a)),
        ]);
    }
    code.extend([
        W::LocalGet(3),
        W::Call(link.import(Import::TimedParallelMatrix)),
    ]);
    let ticket = locals.fresh_i32();
    *measured = Some(ticket);
    array_loop::committed(ticket, code);
    code.push(W::If(BlockType::Empty));
    array_loop::finish(link, ticket, code);
    code.extend([W::Return, W::End, W::End]);
}

type Ops = [(usize, Op)];

// Verify both edges at every nesting level, including the destination of
// the inner exit (the enclosing loop's increment).
fn counted(ops: &Ops, index: u16, exit: usize) -> Option<(&Ops, usize)> {
    let [
        (_, Constant(Number::Int(0))),
        (_, Store(Int, init)),
        (head, Load(Int, i)),
        (_, Load(Int, 3)),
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
        body @ ..,
        (next, Increment(inc, 1)),
        (_, Jump(back)),
    ] = ops
    else {
        return None;
    };
    (*init == index && i == init && inc == init && back == head && *target == exit)
        .then_some((body, *next))
}

fn product(ops: &Ops) -> bool {
    let [loops @ .., (exit, Return(None))] = ops else {
        return false;
    };
    let Some((outer, next_i)) = counted(loops, 4, *exit) else {
        return false;
    };
    // javac may use explicit locals for i*n, a[i*n+k] and k*n.
    let (cached, middle) = match outer {
        [
            (_, Load(Int, 4)),
            (_, Load(Int, 3)),
            (_, Numeric { instructions, .. }),
            (_, Store(Int, 5)),
            rest @ ..,
        ] if matches!(instructions.as_slice(), [W::I32Mul]) => (true, rest),
        _ => (false, outer),
    };
    let Some((inner, next_k)) = counted(middle, if cached { 6 } else { 5 }, next_i) else {
        return false;
    };
    let inner = if cached {
        let [
            (_, Load(Ref(_), 0)),
            (_, Load(Int, 5)),
            (_, Load(Int, 6)),
            (
                _,
                Numeric {
                    instructions: add, ..
                },
            ),
            (
                _,
                ArrayAccess {
                    element: Element::Primitive(b'D'),
                    write: false,
                },
            ),
            (_, Store(Double, 7)),
            (_, Load(Int, 6)),
            (_, Load(Int, 3)),
            (
                _,
                Numeric {
                    instructions: mul, ..
                },
            ),
            (_, Store(Int, 9)),
            rest @ ..,
        ] = inner
        else {
            return false;
        };
        if !matches!(add.as_slice(), [W::I32Add]) || !matches!(mul.as_slice(), [W::I32Mul]) {
            return false;
        }
        rest
    } else {
        inner
    };
    let Some((body, _)) = counted(inner, if cached { 10 } else { 6 }, next_k) else {
        return false;
    };
    // c[i*n+j] += a[i*n+k] * b[k*n+j]
    let [
        (_, Load(Ref(_), 2)),
        expr @ ..,
        (
            _,
            ArrayAccess {
                element: Element::Primitive(b'D'),
                write: false,
            },
        ),
        (
            _,
            Numeric {
                instructions: mul, ..
            },
        ),
        (
            _,
            Numeric {
                instructions: add, ..
            },
        ),
        (
            _,
            ArrayAccess {
                element: Element::Primitive(b'D'),
                write: true,
            },
        ),
    ] = body
    else {
        return false;
    };
    if !matches!(mul.as_slice(), [W::F64Mul]) || !matches!(add.as_slice(), [W::F64Add]) {
        return false;
    }
    let (row, j, krow) = if cached { (5, 10, 9) } else { (4, 6, 5) };
    let Some(
        [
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
                    element: Element::Primitive(b'D'),
                    write: false,
                },
            ),
            rhs @ ..,
        ],
    ) = index(expr, row, j, cached)
    else {
        return false;
    };
    let rhs = if cached {
        let [(_, Load(Double, 7)), rest @ ..] = rhs else {
            return false;
        };
        rest
    } else {
        let [(_, Load(Ref(_), 0)), rest @ ..] = rhs else {
            return false;
        };
        let Some(
            [
                (
                    _,
                    ArrayAccess {
                        element: Element::Primitive(b'D'),
                        write: false,
                    },
                ),
                rest @ ..,
            ],
        ) = index(rest, 4, 5, false)
        else {
            return false;
        };
        rest
    };
    matches!(rhs, [(_,Load(Ref(_),1)),rest @ ..] if matches!(index(rest,krow,j,cached),Some([])))
}

fn index(ops: &Ops, row: u16, column: u16, cached: bool) -> Option<&Ops> {
    let [(_, Load(Int, r)), rest @ ..] = ops else {
        return None;
    };
    let rest = if cached {
        rest
    } else {
        let [
            (_, Load(Int, 3)),
            (_, Numeric { instructions, .. }),
            rest @ ..,
        ] = rest
        else {
            return None;
        };
        if !matches!(instructions.as_slice(), [W::I32Mul]) {
            return None;
        }
        rest
    };
    let [
        (_, Load(Int, c)),
        (_, Numeric { instructions, .. }),
        rest @ ..,
    ] = rest
    else {
        return None;
    };
    (*r == row && *c == column && matches!(instructions.as_slice(), [W::I32Add])).then_some(rest)
}
