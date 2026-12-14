//! Paper dimensions, orientation matrices and indexed page collections.
use super::*;
const LETTER: [f64; 6] = [612., 792., 72., 72., 468., 648.];
const DIMENSIONS: [&str; 6] = [
    "getWidth",
    "getHeight",
    "getImageableX",
    "getImageableY",
    "getImageableWidth",
    "getImageableHeight",
];
const LIST: Builtin = Builtin::Collections(collections::Class::Vector);

fn paper<T: Read + Seek>(l: &mut Linker<T>, c: &mut Code) {
    c.extend(LETTER.map(double));
    c.push(W::StructNew(l.builtin_instance(B(Paper))));
}
pub(super) fn default_page<T: Read + Seek>(l: &mut Linker<T>, c: &mut Code) {
    paper(l, c);
    c.extend([
        W::I32Const(1),
        W::StructNew(l.builtin_instance(B(PageFormat))),
    ])
}
pub(super) fn emit<T: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let Method(owner, n, d, _) = m;
    if owner == Book {
        return book(n, d, class, l, c);
    }
    let dim = DIMENSIONS
        .iter()
        .position(|&name| name == n)
        .map(|i| i as u32);
    match (owner, n) {
        (Paper, "<init>") => {
            for (i, v) in LETTER.into_iter().enumerate() {
                set(class, i as u32, double(v), c)
            }
        }
        (Paper, "clone") => {
            for i in 0..6 {
                field(class, i, 0, c)
            }
            c.push(W::StructNew(class))
        }
        (Paper, "setImageableArea" | "setSize") => {
            let (start, length) = if n == "setSize" { (0, 2) } else { (2, 4) };
            for i in 0..length {
                set(class, start + i, W::LocalGet(1 + i), c)
            }
        }
        (Paper, _) => field(class, dim.unwrap(), 0, c),
        (PageFormat, "<init>") => {
            c.extend([W::LocalGet(0), cast(class)]);
            paper(l, c);
            c.push(write(class, 0));
            set(class, 1, W::I32Const(1), c)
        }
        (PageFormat, "setPaper") => {
            nonnull(1, l, c);
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::LocalGet(1),
                call(B(Paper), "clone", CLONE, l)?,
                write(class, 0),
            ])
        }
        (PageFormat, "clone" | "getPaper") => {
            field(class, 0, 0, c);
            c.push(call(B(Paper), "clone", CLONE, l)?);
            if n == "clone" {
                field(class, 1, 0, c);
                c.push(W::StructNew(class))
            }
        }
        (PageFormat, "setOrientation") => {
            c.extend([W::LocalGet(1), W::I32Const(2), W::I32GtU, W::If(E)]);
            throw(Builtin::IllegalArgumentException, l, c);
            c.push(W::End);
            set(class, 1, W::LocalGet(1), c)
        }
        (PageFormat, "getOrientation") => field(class, 1, 0, c),
        (PageFormat, "getMatrix") => {
            let array = l.classes.load("[D")?;
            for (orientation, values) in [
                (0, [0., -1., 1., 0., 0., 0.]),
                (2, [0., 1., -1., 0., 0., 0.]),
                (1, [1., 0., 0., 1., 0., 0.]),
            ] {
                field(class, 1, 0, c);
                c.extend([W::I32Const(orientation), W::I32Eq, W::If(E)]);
                for (i, v) in values.into_iter().enumerate() {
                    if orientation == 0 && i == 5 {
                        measurement(class, 1, l, c)?
                    } else if orientation == 2 && i == 4 {
                        measurement(class, 0, l, c)?
                    } else {
                        c.push(double(v))
                    }
                }
                c.extend([
                    W::ArrayNewFixed {
                        array_type_index: array,
                        array_size: 6,
                    },
                    W::Return,
                    W::End,
                ])
            }
            c.push(W::Unreachable);
        }
        (PageFormat, _) => {
            let index = dim.unwrap();
            c.extend([
                W::LocalGet(0),
                call(B(PageFormat), "getOrientation", "()I", l)?,
                W::LocalTee(1),
                W::I32Const(1),
                W::I32Eq,
                W::If(E),
            ]);
            measurement(class, index, l, c)?;
            c.extend([W::Return, W::End]);
            if index == 2 || index == 3 {
                c.extend([
                    W::LocalGet(1),
                    W::I32Const(if index == 2 { 0 } else { 2 }),
                    W::I32Eq,
                    W::If(E),
                ]);
                measurement(class, (index ^ 1) - 2, l, c)?;
                measurement(class, index ^ 1, l, c)?;
                measurement(class, (index ^ 1) + 2, l, c)?;
                c.extend([W::F64Add, W::F64Sub, W::Return, W::End]);
            }
            measurement(class, index ^ 1, l, c)?;
            return Ok(vec![I]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
fn measurement<T: Read + Seek>(
    class: u32,
    index: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    field(class, 0, 0, c);
    c.push(call(B(Paper), DIMENSIONS[index as usize], "()D", l)?);
    Ok(())
}
fn book<T: Read + Seek>(
    n: &str,
    d: &str,
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let mut locals = vec![];
    match n {
        "<init>" => {
            let (ty, init) = collections::constructor(class, LIST, "()V", l)?;
            locals.push(R);
            c.extend([W::StructNewDefault(ty), W::LocalTee(1), W::Call(init)]);
            set(class, 0, W::LocalGet(1), c)
        }
        "getNumberOfPages" => {
            field(class, 0, 0, c);
            c.push(call(LIST, "size", "()I", l)?)
        }
        "getPrintable" | "getPageFormat" => {
            field(class, 0, 0, c);
            c.extend([
                W::LocalGet(1),
                call(LIST, "get", "(I)Ljava/lang/Object;", l)?,
                cast(array),
                W::I32Const((n == "getPageFormat") as i32),
                W::ArrayGet(array),
            ])
        }
        "setPage" => {
            nonnull(2, l, c);
            nonnull(3, l, c);
            field(class, 0, 0, c);
            c.extend([
                W::LocalGet(1),
                W::LocalGet(2),
                W::LocalGet(3),
                W::ArrayNewFixed {
                    array_type_index: array,
                    array_size: 2,
                },
                call(LIST, "set", "(ILjava/lang/Object;)Ljava/lang/Object;", l)?,
                W::Drop,
            ])
        }
        "append" => {
            nonnull(1, l, c);
            nonnull(2, l, c);
            let multi = d.ends_with("I)V");
            c.extend([
                W::LocalGet(1),
                W::LocalGet(2),
                W::ArrayNewFixed {
                    array_type_index: array,
                    array_size: 2,
                },
            ]);
            if multi {
                locals.extend([R, I, I]);
                c.push(W::LocalSet(4));
                field(class, 0, 0, c);
                field(class, 0, 0, c);
                c.extend([
                    call(LIST, "size", "()I", l)?,
                    W::LocalTee(5),
                    W::LocalGet(3),
                    W::I32Add,
                    W::LocalTee(6),
                    call(LIST, "setSize", "(I)V", l)?,
                ]);
                c.extend([
                    W::Block(E),
                    W::Loop(E),
                    W::LocalGet(5),
                    W::LocalGet(6),
                    W::I32GeS,
                    W::BrIf(1),
                ]);
                field(class, 0, 0, c);
                c.extend([
                    W::LocalGet(5),
                    W::LocalGet(4),
                    call(LIST, "set", "(ILjava/lang/Object;)Ljava/lang/Object;", l)?,
                    W::Drop,
                    W::LocalGet(5),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(5),
                    W::Br(0),
                    W::End,
                    W::End,
                ]);
            } else {
                locals.push(R);
                c.push(W::LocalSet(3));
                field(class, 0, 0, c);
                c.extend([
                    W::LocalGet(3),
                    call(LIST, "add", "(Ljava/lang/Object;)Z", l)?,
                    W::Drop,
                ]);
            }
        }
        _ => unreachable!(),
    }
    Ok(locals)
}

// A malformed paper uses Letter defaults for nonpositive dimensions and
// offsets. Restrict each printable interval to the physical page.
pub(super) fn validate<T: Read + Seek>(l: &mut Linker<T>, c: &mut Code) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    c.extend([
        W::LocalGet(1),
        call(B(PageFormat), "clone", CLONE, l)?,
        W::LocalTee(2),
        call(B(PageFormat), "getPaper", "()Ljava/awt/print/Paper;", l)?,
        W::LocalSet(3),
    ]);
    for (i, name) in DIMENSIONS.iter().enumerate() {
        let slot = i as u32 + 4;
        c.extend([
            W::LocalGet(3),
            call(B(Paper), name, "()D", l)?,
            W::LocalTee(slot),
            double(0.),
            W::F64Gt,
            W::I32Eqz,
            W::If(E),
            double(LETTER[i]),
            W::LocalSet(slot),
            W::End,
        ]);
    }
    for axis in 0..2 {
        let extent = 4 + axis;
        let origin = 6 + axis;
        let span = 8 + axis;
        c.extend([
            W::LocalGet(span),
            W::LocalGet(extent),
            W::F64Min,
            W::LocalSet(span),
            W::LocalGet(origin),
            W::LocalGet(extent),
            W::LocalGet(span),
            W::F64Sub,
            W::F64Min,
            W::LocalSet(origin),
        ]);
    }
    c.extend([
        W::LocalGet(3),
        W::LocalGet(4),
        W::LocalGet(5),
        call(B(Paper), "setSize", "(DD)V", l)?,
        W::LocalGet(3),
        W::LocalGet(6),
        W::LocalGet(7),
        W::LocalGet(8),
        W::LocalGet(9),
        call(B(Paper), "setImageableArea", "(DDDD)V", l)?,
        W::LocalGet(2),
        W::LocalGet(3),
        call(B(PageFormat), "setPaper", "(Ljava/awt/print/Paper;)V", l)?,
        W::LocalGet(2),
    ]);
    Ok(vec![R, R, F, F, F, F, F, F])
}
