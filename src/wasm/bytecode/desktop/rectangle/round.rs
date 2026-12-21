//! Rounded rectangle tests use the raw arc sizes for the public getters
//! and clamp their absolute values to the frame for geometric operations.
use super::*;

fn finish_if(value: bool, c: &mut Vec<W<'static>>) {
    c.extend([
        W::If(BlockType::Empty),
        W::I32Const(i32::from(value)),
        W::Return,
        W::End,
    ]);
}

pub(super) fn query<R: Read + Seek>(
    rect: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Each axis has a query interval, a frame interval, and a corner radius.
    const LEFT: u32 = 5;
    const RIGHT: u32 = 7;
    const RADIUS: u32 = 9;
    const END: u32 = 11;
    for axis in 0..2 {
        let start = 1 + axis;
        let end = END + axis;
        let left = LEFT + axis;
        let right = RIGHT + axis;
        c.push(W::LocalGet(start));
        if rect {
            c.extend([W::LocalGet(start + 2), W::F64Const(0.0.into()), W::F64Le]);
            finish_if(false, c);
            c.extend([W::LocalGet(start + 2), W::F64Add]);
        }
        c.push(W::LocalSet(end));
        frame_value(0, axis, l, c)?;
        c.push(W::LocalSet(left));
        frame_value(0, axis + 2, l, c)?;
        c.extend([W::LocalTee(right), W::F64Const(0.0.into()), W::F64Le]);
        finish_if(false, c);
        c.push(W::LocalGet(right));
        frame_value(0, axis + 4, l, c)?;
        c.extend([
            W::F64Abs,
            W::F64Min,
            W::F64Const(0.5.into()),
            W::F64Mul,
            W::LocalSet(RADIUS + axis),
            W::LocalGet(left),
            W::LocalGet(right),
            W::F64Add,
            W::LocalSet(right),
            W::LocalGet(end),
            W::LocalGet(left),
            if rect { W::F64Le } else { W::F64Lt },
            W::LocalGet(start),
            W::LocalGet(right),
            W::F64Ge,
            W::I32Or,
        ]);
        finish_if(false, c);
    }
    // Either central strip suffices after excluding disjoint bounding boxes.
    // Otherwise use the nearest corner of the query to test the quarter ellipse.
    for axis in 0..2 {
        let start = 1 + axis;
        let end = END + axis;
        let left = LEFT + axis;
        let right = RIGHT + axis;
        let radius = RADIUS + axis;
        c.extend([
            W::LocalGet(left),
            W::LocalGet(radius),
            W::F64Add,
            W::LocalSet(left),
            W::LocalGet(right),
            W::LocalGet(radius),
            W::F64Sub,
            W::LocalSet(right),
            W::LocalGet(end),
            W::LocalGet(left),
            W::F64Ge,
            W::LocalGet(start),
            W::LocalGet(right),
            W::F64Lt,
            W::I32And,
        ]);
        finish_if(true, c);
        c.extend([
            W::LocalGet(end),
            W::LocalGet(left),
            W::F64Sub,
            W::LocalGet(start),
            W::LocalGet(right),
            W::F64Sub,
            W::LocalGet(end),
            W::LocalGet(left),
            W::F64Lt,
            W::Select,
            W::LocalGet(radius),
            W::F64Div,
            W::LocalTee(start),
            W::LocalGet(start),
            W::F64Mul,
        ]);
    }
    c.extend([W::F64Add, W::F64Const(1.0.into()), W::F64Le]);
    Ok(vec![ValType::F64; if rect { 8 } else { 10 }])
}

// Each coordinate is origin + frame span * first + arc diameter * second.
// K is the cubic tangent inset used for a quarter-circle in OpenJDK.
const K: f64 = 0.22385762508460333;
pub(super) const SEGMENTS: [&[(f64, f64)]; 9] = [
    &[(0., 0.), (0., 0.5)],
    &[(0., 0.), (1., -0.5)],
    &[(0., 0.), (1., -K), (0., K), (1., 0.), (0., 0.5), (1., 0.)],
    &[(1., -0.5), (1., 0.)],
    &[(1., -K), (1., 0.), (1., 0.), (1., -K), (1., 0.), (1., -0.5)],
    &[(1., 0.), (0., 0.5)],
    &[(1., 0.), (0., K), (1., -K), (0., 0.), (1., -0.5), (0., 0.)],
    &[(0., 0.5), (0., 0.)],
    &[(0., K), (0., 0.), (0., 0.), (0., K), (0., 0.), (0., 0.5)],
];
