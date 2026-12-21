//! Ellipse queries and cubic path iteration shared with rounded rectangles.
use super::*;
use crate::wasm::bytecode::documents::throw;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Point,
    Contains,
    Intersects,
    Path,
    Rule,
    Next,
    Done,
    Read(bool),
}

const TX: u32 = 4;
const INDEX: u32 = 5;
const ELLIPSE: Builtin = Builtin::Desktop(Ellipse2D);
impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let rounded = matches!(
            l.classes.builtin(class),
            Some(ROUND | Builtin::Desktop(RoundIterator))
        );
        let close = if rounded { 9 } else { 5 };
        match self {
            Self::Point | Self::Intersects => return query(matches!(self, Self::Intersects), l, c),
            Self::Contains => {
                if rounded {
                    reject_nonpositive(3, c);
                    reject_nonpositive(4, c);
                }
                let contains = virtual_call(
                    if rounded { ROUND } else { ELLIPSE },
                    "contains",
                    "(DD)Z",
                    l,
                )?;
                for corner in 0..4 {
                    c.push(W::LocalGet(0));
                    for axis in 0..2 {
                        c.push(W::LocalGet(1 + axis));
                        if corner & (1 << axis) != 0 {
                            c.extend([W::LocalGet(3 + axis), W::F64Add]);
                        }
                    }
                    c.push(W::Call(contains));
                    if corner != 3 {
                        c.extend([
                            W::I32Eqz,
                            W::If(BlockType::Empty),
                            W::I32Const(0),
                            W::Return,
                            W::End,
                        ]);
                    }
                }
            }
            Self::Path => {
                // Freeze the frame, but keep the live transform reference.
                for axis in 0..4 {
                    frame_value(0, axis, l, c)?;
                    if axis >= 2 {
                        c.push(W::LocalTee(axis));
                    }
                }
                c.extend([W::LocalGet(1), W::I32Const(close + 1), W::I32Const(0)]);
                for size in [2, 3] {
                    c.extend([W::LocalGet(size), W::F64Const(0.0.into()), W::F64Lt]);
                }
                c.extend([W::I32Or, W::Select]);
                if rounded {
                    for axis in 0..2 {
                        c.push(W::LocalGet(axis + 2));
                        frame_value(0, axis + 4, l, c)?;
                        c.extend([W::F64Abs, W::F64Min]);
                    }
                }
                c.push(W::StructNew(l.builtin_instance(Builtin::Desktop(
                    if rounded {
                        RoundIterator
                    } else {
                        EllipseIterator
                    },
                ))));
                return Ok(vec![ValType::F64; 2]);
            }
            Self::Rule => c.push(W::I32Const(1)),
            Self::Next => {
                c.extend([W::LocalGet(0), cast(class)]);
                get(class, 0, INDEX, c);
                c.extend([
                    W::I32Const(1),
                    W::I32Add,
                    W::StructSet {
                        struct_type_index: class,
                        field_index: INDEX,
                    },
                ]);
            }
            Self::Done => done(class, close, c),
            Self::Read(float) => read(class, float, rounded, close, l, c)?,
        }
        Ok(vec![])
    }
}

fn reject_nonpositive(slot: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(slot),
        W::F64Const(0.0.into()),
        W::F64Le,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
}

fn query<R: Read + Seek>(
    rect: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let size = if rect { 5 } else { 3 };
    if rect {
        for i in [3, 4] {
            reject_nonpositive(i, c);
        }
    }
    for axis in 0..2 {
        frame_value(0, axis + 2, l, c)?;
        c.push(W::LocalSet(size));
        reject_nonpositive(size, c);
        let coord = axis + 1;
        c.push(W::LocalGet(coord));
        frame_value(0, axis, l, c)?;
        c.extend([
            W::F64Sub,
            W::LocalGet(size),
            W::F64Div,
            W::F64Const(0.5.into()),
            W::F64Sub,
            W::LocalSet(coord),
        ]);
        if rect {
            // Use the nearest point on each normalized interval.
            c.extend([
                W::LocalGet(coord),
                W::F64Const(0.0.into()),
                W::F64Gt,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(coord),
                W::LocalGet(coord + 2),
                W::LocalGet(size),
                W::F64Div,
                W::F64Add,
                W::LocalTee(coord),
                W::F64Const(0.0.into()),
                W::F64Lt,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::F64Const(0.0.into()),
                W::LocalSet(coord),
                W::End,
                W::End,
            ]);
        }
        c.extend([W::LocalGet(coord), W::LocalGet(coord), W::F64Mul]);
    }
    c.extend([W::F64Add, W::F64Const(0.25.into()), W::F64Lt]);
    Ok(vec![ValType::F64])
}

fn done(class: u32, close: i32, c: &mut Vec<W<'static>>) {
    get(class, 0, INDEX, c);
    c.extend([W::I32Const(close), W::I32GtS]);
}

// Four cubic arcs spanning one quadrant each. The tangent distance is
// 4/3 * tan(pi/8) times the radius.
const DELTA: f64 = 0.5522847498307933 * 0.5;
const HI: f64 = 0.5 + DELTA;
const LO: f64 = 0.5 - DELTA;
const SEGMENTS: [&[f64]; 5] = [
    &[1., 0.5],
    &[1., HI, HI, 1., 0.5, 1.],
    &[LO, 1., 0., HI, 0., 0.5],
    &[0., LO, LO, 0., 0.5, 0.],
    &[HI, 0., 1., LO, 1., 0.5],
];

fn read<R: Read + Seek>(
    class: u32,
    float: bool,
    rounded: bool,
    close: i32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = l.classes.load(if float { "[F" } else { "[D" })?;
    let desc = if float { "([FI[FII)V" } else { "([DI[DII)V" };
    let transform = virtual_call(Builtin::Desktop(AffineTransform), "transform", desc, l)?;
    done(class, close, c);
    c.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        l.exception(Builtin::NoSuchElementException),
        literal(
            if rounded {
                "roundrect iterator out of bounds"
            } else {
                "ellipse iterator out of bounds"
            },
            l,
        ),
        c,
    );
    c.push(W::End);
    get(class, 0, INDEX, c);
    c.extend([
        W::I32Const(close),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::I32Const(4),
        W::Return,
        W::End,
    ]);
    nonnull(1, l, c);
    for index in 0..close as usize {
        let length = if rounded {
            round::SEGMENTS[index].len()
        } else {
            SEGMENTS[index].len()
        };
        get(class, 0, INDEX, c);
        c.extend([W::I32Const(index as i32), W::I32Eq, W::If(BlockType::Empty)]);
        for i in 0..length {
            let (fraction, arc) = if rounded {
                round::SEGMENTS[index][i]
            } else {
                (SEGMENTS[index][i], 0.0)
            };
            let axis = (i % 2) as u32;
            c.extend([
                W::LocalGet(1),
                cast(array),
                W::ArrayLen,
                W::I32Const(i as i32),
                W::I32LeU,
                W::If(BlockType::Empty),
            ]);
            throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
            c.extend([W::End, W::LocalGet(1), cast(array), W::I32Const(i as i32)]);
            get(class, 0, axis, c);
            get(class, 0, axis + 2, c);
            c.extend([W::F64Const(fraction.into()), W::F64Mul, W::F64Add]);
            if rounded {
                get(class, 0, 6 + axis, c);
                c.extend([W::F64Const(arc.into()), W::F64Mul, W::F64Add]);
            }
            if float {
                c.push(W::F32DemoteF64);
            }
            c.push(W::ArraySet(array));
        }
        get(class, 0, TX, c);
        c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
        get(class, 0, TX, c);
        let kind = if index == 0 {
            0
        } else if length == 2 {
            1
        } else {
            3
        };
        c.extend([
            W::LocalGet(1),
            W::I32Const(0),
            W::LocalGet(1),
            W::I32Const(0),
            W::I32Const((length / 2) as i32),
            W::Call(transform),
            W::End,
            W::I32Const(kind),
            W::Return,
            W::End,
        ]);
    }
    c.push(W::Unreachable);
    Ok(())
}
