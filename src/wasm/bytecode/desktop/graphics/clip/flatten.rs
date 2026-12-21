//! Lazy path flattening. Each split saves only the right half, so a caller
//! that stops after a few segments need not traverse the rest of the curve.
use super::*;
use crate::wasm::bytecode::collections;
use crate::wasm::bytecode::documents::{cast, nonnull, throw};

const SOURCE: u32 = 0;
const TOLERANCE: u32 = 1;
const LIMIT: u32 = 2;
const BUFFER: u32 = 3;
const PENDING: u32 = 4;
const X: u32 = 5;
const MOVE_X: u32 = 7;
const KIND: u32 = 9;
const D: ValType = ValType::F64;
const I: ValType = ValType::I32;
const ITERATOR: Builtin = Builtin::Desktop(PathIterator);
const FLATTEN: Builtin = Builtin::Desktop(FlatteningPathIterator);
pub(in crate::wasm::bytecode::desktop) const FIELDS: &[ValType] =
    &[PAYLOAD, D, I, PAYLOAD, PAYLOAD, D, D, D, D, I];
// A branch stores the previous branch, subdivision depth and up to three
// coordinate pairs. Its start is the endpoint of the preceding leaf.
pub(in crate::wasm::bytecode::desktop) const BRANCH_FIELDS: &[ValType] =
    &[PAYLOAD, I, D, D, D, D, D, D];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Shape,
    New(bool),
    Rule,
    Flatness,
    Limit,
    Next,
    Done,
    Read(bool),
}

fn get(class: u32, slot: u32, c: &mut Vec<W<'static>>) {
    rectangle::get(class, 0, slot, c);
}
fn assign(
    class: u32,
    slot: u32,
    c: &mut Vec<W<'static>>,
    value: impl FnOnce(&mut Vec<W<'static>>),
) {
    c.extend([W::LocalGet(0), cast(class)]);
    value(c);
    c.push(W::StructSet {
        struct_type_index: class,
        field_index: slot,
    });
}
fn done(class: u32, c: &mut Vec<W<'static>>) {
    get(class, KIND, c);
    c.extend([W::I32Const(-1), W::I32Eq]);
}
impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Shape | Self::New(false) => {
                let (target, init) = collections::constructor(
                    class,
                    FLATTEN,
                    "(Ljava/awt/geom/PathIterator;DI)V",
                    l,
                )?;
                if matches!(self, Self::Shape) {
                    c.extend([
                        W::StructNewDefault(target),
                        W::LocalTee(3),
                        W::LocalGet(0),
                        W::LocalGet(1),
                        W::Call(virtual_call(
                            Builtin::Desktop(Shape),
                            "getPathIterator",
                            ITERATE,
                            l,
                        )?),
                    ]);
                } else {
                    c.extend([W::LocalGet(0), W::LocalGet(1)]);
                }
                c.extend([W::LocalGet(2), W::I32Const(10), W::Call(init)]);
                if matches!(self, Self::Shape) {
                    c.push(W::LocalGet(3));
                    return Ok(vec![PAYLOAD]);
                }
            }
            Self::New(true) => {
                for (test, msg) in [
                    (
                        [W::LocalGet(2), W::F64Const(0.0.into()), W::F64Lt],
                        "flatness must be >= 0",
                    ),
                    (
                        [W::LocalGet(3), W::I32Const(0), W::I32LtS],
                        "limit must be >= 0",
                    ),
                ] {
                    c.extend(test);
                    c.push(W::If(BlockType::Empty));
                    exceptions::throw_new_with_message(
                        l.exception(Builtin::IllegalArgumentException),
                        literal(msg, l),
                        c,
                    );
                    c.push(W::End);
                }
                nonnull(1, l, c);
                let array = l.classes.load("[D")?;
                assign(class, SOURCE, c, |c| c.push(W::LocalGet(1)));
                assign(class, TOLERANCE, c, |c| {
                    c.extend([W::LocalGet(2), W::LocalGet(2), W::F64Mul])
                });
                assign(class, LIMIT, c, |c| c.push(W::LocalGet(3)));
                assign(class, BUFFER, c, |c| {
                    c.extend([W::I32Const(6), W::ArrayNewDefault(array)])
                });
                return advance(true, class, l, c);
            }
            Self::Rule => {
                get(class, SOURCE, c);
                c.push(W::Call(virtual_call(ITERATOR, "getWindingRule", "()I", l)?));
            }
            Self::Flatness => {
                get(class, TOLERANCE, c);
                c.push(W::F64Sqrt);
            }
            Self::Limit => get(class, LIMIT, c),
            Self::Next => return advance(false, class, l, c),
            Self::Done => done(class, c),
            Self::Read(float) => {
                done(class, c);
                c.push(W::If(BlockType::Empty));
                exceptions::throw_new_with_message(
                    l.exception(Builtin::NoSuchElementException),
                    literal("flattening iterator out of bounds", l),
                    c,
                );
                c.push(W::End);
                get(class, KIND, c);
                c.extend([
                    W::I32Const(4),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::I32Const(4),
                    W::Return,
                    W::End,
                ]);
                nonnull(1, l, c);
                let array = l.classes.load(if float { "[F" } else { "[D" })?;
                for i in 0..2 {
                    c.extend([
                        W::LocalGet(1),
                        cast(array),
                        W::ArrayLen,
                        W::I32Const(i),
                        W::I32LeU,
                        W::If(BlockType::Empty),
                    ]);
                    throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
                    c.extend([W::End, W::LocalGet(1), cast(array), W::I32Const(i)]);
                    get(class, X + i as u32, c);
                    if float {
                        c.push(W::F32DemoteF64);
                    }
                    c.push(W::ArraySet(array));
                }
                get(class, KIND, c);
                c.extend([W::I32Const(0), W::I32Ne]);
            }
        }
        Ok(vec![])
    }
}

// The two entry points share the same scratch local indices.
const BRANCH: u32 = 4;
const DEPTH: u32 = 5;
const TYPE: u32 = 6;
const POINT: u32 = 7;
const RIGHT: u32 = 15;

fn advance<R: Read + Seek>(
    first: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let branch = l.builtin_instance(Builtin::Desktop(CurveBranch));
    let array = l.classes.load("[D")?;
    get(class, PENDING, c);
    c.extend([W::LocalTee(BRANCH), W::RefIsNull, W::If(BlockType::Empty)]);
    if !first {
        get(class, SOURCE, c);
        c.push(W::Call(virtual_call(ITERATOR, "next", "()V", l)?));
    }
    get(class, SOURCE, c);
    c.extend([
        W::Call(virtual_call(ITERATOR, "isDone", "()Z", l)?),
        W::If(BlockType::Empty),
    ]);
    assign(class, KIND, c, |c| c.push(W::I32Const(-1)));
    c.extend([W::Return, W::End]);
    let current = virtual_call(ITERATOR, "currentSegment", "([D)I", l)?;
    assign(class, KIND, c, |c| {
        get(class, SOURCE, c);
        get(class, BUFFER, c);
        c.extend([W::Call(current), W::LocalTee(TYPE)]);
    });
    // Closing the subpath also resets the next curve's start.
    c.extend([
        W::LocalGet(TYPE),
        W::I32Const(4),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    for i in 0..2 {
        assign(class, X + i, c, |c| get(class, MOVE_X + i, c));
    }
    c.extend([W::Return, W::End]);
    for i in 0..6 {
        get(class, BUFFER, c);
        c.extend([
            cast(array),
            W::I32Const(i),
            W::ArrayGet(array),
            W::LocalSet(POINT + 2 + i as u32),
        ]);
    }
    c.extend([
        W::LocalGet(TYPE),
        W::I32Const(2),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    for i in 0..2 {
        assign(class, X + i, c, |c| c.push(W::LocalGet(POINT + 2 + i)));
    }
    c.extend([W::LocalGet(TYPE), W::I32Eqz, W::If(BlockType::Empty)]);
    for i in 0..2 {
        assign(class, MOVE_X + i, c, |c| c.push(W::LocalGet(POINT + 2 + i)));
    }
    c.extend([W::End, W::Return, W::End, W::Else]);
    // Resume a saved half without advancing the source iterator.
    assign(class, PENDING, c, |c| rectangle::get(branch, BRANCH, 0, c));
    rectangle::get(branch, BRANCH, 1, c);
    c.push(W::LocalSet(DEPTH));
    for i in 0..6 {
        rectangle::get(branch, BRANCH, i + 2, c);
        c.push(W::LocalSet(POINT + 2 + i));
    }
    get(class, KIND, c);
    c.extend([W::LocalSet(TYPE), W::End]);
    for i in 0..2 {
        get(class, X + i, c);
        c.push(W::LocalSet(POINT + i));
    }
    let dist = static_call(
        class,
        Builtin::Desktop(Line2D),
        "ptSegDistSq",
        "(DDDDDD)D",
        l,
    )?;
    c.extend([
        W::LocalGet(TYPE),
        W::I32Const(2),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    for degree in [2, 3] {
        c.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(DEPTH),
        ]);
        get(class, LIMIT, c);
        c.extend([W::I32GeS, W::BrIf(1)]);
        for control in 1..degree {
            for i in [0, degree, control] {
                c.extend([W::LocalGet(POINT + 2 * i), W::LocalGet(POINT + 2 * i + 1)]);
            }
            c.push(W::Call(dist));
            if control > 1 {
                c.push(W::F64Max);
            }
        }
        get(class, TOLERANCE, c);
        c.extend([W::F64Lt, W::BrIf(1)]);
        subdivide(degree, c);
        assign(class, PENDING, c, |c| {
            get(class, PENDING, c);
            c.extend([
                W::LocalGet(DEPTH),
                W::I32Const(1),
                W::I32Add,
                W::LocalTee(DEPTH),
            ]);
            c.extend((RIGHT..RIGHT + 6).map(W::LocalGet));
            c.push(W::StructNew(branch));
        });
        c.extend([W::Br(0), W::End, W::End]);
        for i in 0..2 {
            assign(class, X + i, c, |c| {
                c.push(W::LocalGet(POINT + degree * 2 + i))
            });
        }
        c.push(if degree == 2 { W::Else } else { W::End });
    }
    let mut locals = if first { vec![] } else { vec![I; 3] };
    locals.extend([PAYLOAD, I, I]);
    locals.extend([D; 14]);
    Ok(locals)
}

// De Casteljau at t=1/2. Keep the left half in POINT and collect the
// right edge of the interpolation triangle in reverse order in RIGHT.
fn subdivide(degree: u32, c: &mut Vec<W<'static>>) {
    for level in 0..degree {
        for axis in 0..2 {
            c.extend([
                W::LocalGet(POINT + 2 * degree + axis),
                W::LocalSet(RIGHT + 2 * (degree - level - 1) + axis),
            ]);
            for p in (level + 1..=degree).rev() {
                let slot = POINT + 2 * p + axis;
                c.extend([
                    W::LocalGet(slot - 2),
                    W::LocalGet(slot),
                    W::F64Add,
                    W::F64Const(0.5.into()),
                    W::F64Mul,
                    W::LocalSet(slot),
                ]);
            }
        }
    }
}
