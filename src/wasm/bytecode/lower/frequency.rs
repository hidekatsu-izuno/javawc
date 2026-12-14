//! Eliminate a method-local frequency table only when its complete lifetime,
//! including every boxed reference and every control-flow edge, is visible.
use super::*;
use crate::java::classfile::Number;

pub(super) fn emit<R: Read + Seek>(
    ops: &[(usize, Op)],
    signature: &Signature,
    locals: &mut Locals,
    link: &mut Linker<R>,
    code: &mut Instructions,
) {
    use Value::{Int, Ref};
    let [Ref(array)] = signature.params.as_slice() else {
        return;
    };
    if signature.result != Some(Int)
        || !matches!(
            link.classes.component(*array),
            Some(Component::Primitive(b'I'))
        )
    {
        return;
    }
    let (collection, interface, duplicates) = if ops.len() == 47 {
        if !frequency(ops) {
            return;
        }
        ("java/util/HashMap", "java/util/Map", None)
    } else if let Some(duplicates) = set_scan(ops) {
        ("java/util/HashSet", "java/util/Set", Some(duplicates))
    } else {
        return;
    };
    let mut types = [0; 3];
    for (slot, name) in types
        .iter_mut()
        .zip([collection, "java/lang/Integer", interface])
    {
        let Ok(id) = link.classes.load(name) else {
            return;
        };
        if link.classes.builtin(id).is_none() {
            return;
        }
        *slot = id;
    }
    // Preserve the original null exception (including its source line) and
    // retain individual element reads when other Java threads may run.
    code.extend([
        W::Block(BlockType::Empty),
        W::Call(link.single_threaded_scan()),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(*array)),
        W::I32Eqz,
        W::BrIf(0),
        W::Call(link.initialize(types[0])),
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(*array)),
        W::ArrayLen,
        W::If(BlockType::Empty),
        W::Call(link.initialize(types[1])),
        W::Else,
        // No boxing or table operation is reachable on an empty array.
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(*array)),
    ]);
    if let Some(duplicates) = duplicates {
        code.push(W::I32Const(i32::from(duplicates)));
        code.push(W::Call(link.import(Import::IntSetScan)));
    } else {
        code.push(W::Call(link.import(Import::MaxIntFrequency)));
    }
    // All normal results are nonnegative. On failed table growth retry
    // in Java. The guarded scan performs no writes or user callbacks.
    let result = locals.index(Location::Temporary(0), Int);
    code.extend([
        W::LocalTee(result),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(0),
        W::LocalGet(result),
        W::Return,
        W::End,
    ]);
}

fn frequency(ops: &[(usize, Op)]) -> bool {
    use Op::*;
    use Value::{Int, Ref};
    let [
        (_, New { name, .. }),
        (
            _,
            Duplicate {
                width: 1,
                beneath: 0,
            },
        ),
        (
            _,
            Call {
                kind: CallKind::Special,
                method: init,
                interface: false,
                ..
            },
        ),
        (_, Store(Ref(_), 1)),
        (_, Constant(Number::Int(0))),
        (_, Store(Int, 2)),
        (_, Load(Ref(_), 0)),
        (_, Store(Ref(_), 3)),
        (_, Load(Ref(_), 3)),
        (_, ArrayLength),
        (_, Store(Int, 4)),
        (_, Constant(Number::Int(0))),
        (_, Store(Int, 5)),
        (head, Load(Int, 5)),
        (_, Load(Int, 4)),
        (
            _,
            Branch {
                target: done,
                comparison:
                    Comparison::Int {
                        instruction: W::I32GeS,
                        unary: false,
                    },
            },
        ),
        (_, Load(Ref(_), 3)),
        (_, Load(Int, 5)),
        (
            _,
            ArrayAccess {
                element: Element::Primitive(b'I'),
                write: false,
            },
        ),
        (_, Store(Int, 6)),
        (_, Load(Ref(_), 1)),
        (_, Load(Int, 6)),
        (_, key1),
        (_, Constant(Number::Int(0))),
        (_, zero),
        (_, get),
        (
            _,
            Cast {
                class, test: false, ..
            },
        ),
        (
            _,
            Call {
                kind: CallKind::Virtual,
                method: unbox,
                interface: false,
                ..
            },
        ),
        (_, Constant(Number::Int(1))),
        (_, Numeric { instructions, .. }),
        (_, Store(Int, 7)),
        (_, Load(Ref(_), 1)),
        (_, Load(Int, 6)),
        (_, key2),
        (_, Load(Int, 7)),
        (_, value),
        (_, put),
        (_, Drop(1)),
        (_, Load(Int, 7)),
        (_, Load(Int, 2)),
        (
            _,
            Branch {
                target: skip,
                comparison:
                    Comparison::Int {
                        instruction: W::I32LeS,
                        unary: false,
                    },
            },
        ),
        (_, Load(Int, 7)),
        (_, Store(Int, 2)),
        (next, Increment(5, 1)),
        (_, Jump(back)),
        (exit, Load(Int, 2)),
        (_, Return(Some(Int))),
    ] = ops
    else {
        return false;
    };
    const INTEGER: &str = "java/lang/Integer";
    if name != "java/util/HashMap"
        || init.class != *name
        || init.name != CONSTRUCTOR
        || init.descriptor != "()V"
        || class != INTEGER
        || unbox.class != INTEGER
        || unbox.name != "intValue"
        || unbox.descriptor != "()I"
        || !matches!(instructions.as_slice(), [W::I32Add])
        || head != back
        || exit != done
        || next != skip
    {
        return false;
    }
    for op in [key1, zero, key2, value] {
        let Call {
            kind: CallKind::Static,
            method,
            interface: false,
            ..
        } = op
        else {
            return false;
        };
        if method.class != INTEGER
            || method.name != "valueOf"
            || method.descriptor != "(I)Ljava/lang/Integer;"
        {
            return false;
        }
    }
    for (op, expected) in [(get, "getOrDefault"), (put, "put")] {
        let Call {
            kind: CallKind::Interface(3),
            method,
            interface: true,
            ..
        } = op
        else {
            return false;
        };
        if method.class != "java/util/Map"
            || method.name != expected
            || method.descriptor != "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;"
        {
            return false;
        }
    }
    true
}

fn set_scan(ops: &[(usize, Op)]) -> Option<bool> {
    use Op::*;
    use Value::{Int, Ref};
    let [
        (_, New { name, .. }),
        (
            _,
            Duplicate {
                width: 1,
                beneath: 0,
            },
        ),
        (
            _,
            Call {
                kind: CallKind::Special,
                method: init,
                interface: false,
                ..
            },
        ),
        (_, Store(Ref(_), 1)),
        (_, Load(Ref(_), 0)),
        (_, Store(Ref(_), 2)),
        (_, Load(Ref(_), 2)),
        (_, ArrayLength),
        (_, Store(Int, 3)),
        (_, Constant(Number::Int(0))),
        (_, Store(Int, 4)),
        (head, Load(Int, 4)),
        (_, Load(Int, 3)),
        (
            _,
            Branch {
                target: done,
                comparison:
                    Comparison::Int {
                        instruction: W::I32GeS,
                        unary: false,
                    },
            },
        ),
        (_, Load(Ref(_), 2)),
        (_, Load(Int, 4)),
        (
            _,
            ArrayAccess {
                element: Element::Primitive(b'I'),
                write: false,
            },
        ),
        (_, Store(Int, 5)),
        (_, Load(Ref(_), 1)),
        (_, Load(Int, 5)),
        (
            _,
            Call {
                kind: CallKind::Static,
                method: boxed,
                interface: false,
                ..
            },
        ),
        (
            _,
            Call {
                kind: CallKind::Interface(2),
                method: add,
                interface: true,
                ..
            },
        ),
        tail @ ..,
    ] = ops
    else {
        return None;
    };
    if name != "java/util/HashSet"
        || init.class != *name
        || init.name != CONSTRUCTOR
        || init.descriptor != "()V"
        || boxed.class != "java/lang/Integer"
        || boxed.name != "valueOf"
        || boxed.descriptor != "(I)Ljava/lang/Integer;"
        || add.class != "java/util/Set"
        || add.name != "add"
        || add.descriptor != "(Ljava/lang/Object;)Z"
    {
        return None;
    }
    match tail {
        [
            (_, Drop(1)),
            (_, Increment(4, 1)),
            (_, Jump(back)),
            (exit, Load(Ref(_), 1)),
            (
                _,
                Call {
                    kind: CallKind::Interface(1),
                    method: size,
                    interface: true,
                    ..
                },
            ),
            (_, Return(Some(Int))),
        ] if head == back
            && done == exit
            && size.class == "java/util/Set"
            && size.name == "size"
            && size.descriptor == "()I" =>
        {
            Some(false)
        }
        [
            (
                _,
                Branch {
                    target: skip,
                    comparison:
                        Comparison::Int {
                            instruction: W::I32Ne,
                            unary: true,
                        },
                },
            ),
            (_, Constant(Number::Int(1))),
            (_, Return(Some(Int))),
            (next, Increment(4, 1)),
            (_, Jump(back)),
            (exit, Constant(Number::Int(0))),
            (_, Return(Some(Int))),
        ] if head == back && done == exit && next == skip => Some(true),
        _ => None,
    }
}
