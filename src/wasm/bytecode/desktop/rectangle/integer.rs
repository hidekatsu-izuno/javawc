//! Mutable AWT rectangles. All integral intermediate edges are exact in f64.
//! Saturate only after subtracting the clipped origin from the far edge.
use super::*;
use W::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    New(bool, bool),
    Get(bool),
    Set(bool, bool),
    Point(bool),
    Contains(bool),
    Adjust(bool),
    Union,
    Add(bool),
}

pub(super) fn emit<R: Read + Seek>(
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let mut locals = vec![];
    let pair = |size| Builtin::Desktop(if size { Dimension } else { Point });
    let store = |field_index| StructSet {
        struct_type_index: class,
        field_index,
    };
    match op {
        Op::New(location, size) => {
            for arg in 1..=u32::from(location) + u32::from(size) {
                nonnull(arg, l, c);
            }
            for i in 0..4 {
                c.extend([LocalGet(0), cast(class)]);
                if (i < 2 && location) || (i >= 2 && size) {
                    get(
                        l.classes.load_builtin(pair(i >= 2)),
                        if i >= 2 && location { 2 } else { 1 },
                        i % 2,
                        c,
                    );
                } else {
                    c.push(I32Const(0));
                }
                c.push(store(i));
            }
        }
        Op::Get(size) => {
            for i in 0..2 {
                get(class, 0, 2 * u32::from(size) + i, c);
            }
            c.push(StructNew(l.builtin_instance(pair(size))));
        }
        Op::Set(size, object) => {
            if object {
                nonnull(1, l, c);
            }
            for i in 0..2 {
                c.extend([LocalGet(0), cast(class)]);
                if object {
                    get(l.classes.load_builtin(pair(size)), 1, i, c);
                } else {
                    c.push(LocalGet(i + 1));
                }
                c.push(store(2 * u32::from(size) + i));
            }
        }
        Op::Point(add) => {
            nonnull(1, l, c);
            c.push(LocalGet(0));
            for i in 0..2 {
                get(l.classes.load_builtin(point::OWNER), 1, i, c);
            }
            let (name, sig) = if add {
                ("add", "(II)V")
            } else {
                ("contains", "(II)Z")
            };
            c.push(Call(virtual_call(OWNER, name, sig, l)?));
        }
        Op::Contains(true) => {
            nonnull(1, l, c);
            c.push(LocalGet(0));
            for i in 0..4 {
                get(class, 1, i, c);
            }
            c.push(Call(virtual_call(OWNER, "contains", "(IIII)Z", l)?));
        }
        Op::Contains(false) => {
            for axis in 0..2 {
                let start = axis + 1;
                let size = start + 2;
                get(class, 0, axis + 2, c);
                c.extend([LocalGet(size), I32Or, I32Const(0), I32GeS, LocalGet(start)]);
                get(class, 0, axis, c);
                c.extend([I32GeS, I32And, LocalGet(start), I64ExtendI32S]);
                bound(class, 0, axis, axis + 2, false, c);
                c.extend([
                    I64LtS,
                    I32And,
                    LocalGet(start),
                    I64ExtendI32S,
                    LocalGet(size),
                    I64ExtendI32S,
                    I64Add,
                ]);
                bound(class, 0, axis, axis + 2, false, c);
                c.extend([I64LeS, I32And]);
                if axis == 1 {
                    c.push(I32And);
                }
            }
        }
        Op::Union => {
            nonnull(1, l, c);
            for i in 0..4 {
                get(class, 0, i, c);
            }
            c.extend([
                StructNew(l.builtin_instance(OWNER)),
                LocalTee(2),
                LocalGet(1),
                Call(virtual_call(OWNER, "add", COPY_INTO, l)?),
                LocalGet(2),
            ]);
            locals.push(PAYLOAD);
        }
        Op::Add(rect) => {
            if rect {
                nonnull(1, l, c);
            }
            let invalid = |obj, c: &mut Vec<W<'static>>| {
                get(class, obj, WIDTH, c);
                get(class, obj, HEIGHT, c);
                c.extend([I32Or, I32Const(0), I32LtS]);
            };
            invalid(0, c);
            c.push(If(BlockType::Empty));
            for i in 0..4 {
                c.extend([LocalGet(0), cast(class)]);
                if rect {
                    get(class, 1, i, c);
                } else if i < 2 {
                    c.push(LocalGet(i + 1));
                } else {
                    c.push(I32Const(0));
                }
                c.push(store(i));
            }
            c.extend([Return, End]);
            if rect {
                invalid(1, c);
                c.extend([If(BlockType::Empty), Return, End]);
            }
            let origin = if rect { 2 } else { 3 };
            locals.push(ValType::F64);
            for axis in 0..2 {
                let other = |c: &mut Vec<W<'static>>| {
                    if rect {
                        get(class, 1, axis, c);
                    } else {
                        c.push(LocalGet(axis + 1));
                    }
                    c.push(F64ConvertI32S);
                };
                get(class, 0, axis, c);
                c.push(F64ConvertI32S);
                other(c);
                c.extend([F64Min, LocalSet(origin), LocalGet(0), cast(class)]);
                bound(class, 0, axis, axis + 2, true, c);
                if rect {
                    bound(class, 1, axis, axis + 2, true, c);
                } else {
                    other(c);
                }
                c.extend([
                    F64Max,
                    LocalGet(origin),
                    F64Sub,
                    I32TruncSatF64S,
                    store(axis + 2),
                    LocalGet(0),
                    cast(class),
                    LocalGet(origin),
                    I32TruncSatF64S,
                    store(axis),
                ]);
            }
        }
        Op::Adjust(grow) => {
            locals.extend([ValType::F64, ValType::F64, ValType::I32]);
            for axis in 0..2 {
                get(class, 0, axis, c);
                c.extend([
                    F64ConvertI32S,
                    LocalGet(axis + 1),
                    F64ConvertI32S,
                    if grow { F64Sub } else { F64Add },
                    LocalTee(3),
                    I32TruncSatF64S,
                    LocalSet(5),
                ]);
                bound(class, 0, axis, axis + 2, true, c);
                c.extend([
                    LocalGet(axis + 1),
                    F64ConvertI32S,
                    F64Add,
                    LocalSet(4),
                    LocalGet(0),
                    cast(class),
                    LocalGet(4),
                    LocalGet(3),
                    LocalGet(5),
                    F64ConvertI32S,
                    LocalGet(4),
                    LocalGet(3),
                    F64Lt,
                    Select,
                    F64Sub,
                    I32TruncSatF64S,
                    store(axis + 2),
                    LocalGet(0),
                    cast(class),
                    LocalGet(5),
                    store(axis),
                ]);
            }
        }
    }
    Ok(locals)
}
