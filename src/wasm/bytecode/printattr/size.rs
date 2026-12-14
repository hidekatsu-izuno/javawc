use super::*;
fn setup<R: Read + Seek>(kind: Class, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let ty = l.builtin_instance(B(kind));
    c.push(W::Call(l.initialize(ty)))
}
fn paper<R: Read + Seek>(value: i32, l: &mut Linker<R>) -> W<'static> {
    if let Some(&(name, _, _)) = MediaSizeName.enumeration().iter().find(|v| v.1 == value) {
        W::GlobalGet(l.object_constant(B(MediaSizeName), name).index)
    } else {
        W::RefNull(NULL_REF)
    }
}
pub(super) fn constant<R: Read + Seek>(
    kind: Class,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let &(_, _, x, y, v) = api::SIZES
        .iter()
        .find(|r| r.0 == kind && r.1 == name)
        .unwrap();
    setup(MediaSizeName, l, c);
    c.extend([
        W::I32Const(x),
        W::I32Const(y),
        paper(v, l),
        W::StructNew(l.builtin_instance(B(MediaSize))),
    ])
}
fn find<R: Read + Seek>(closest: bool, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Vec<ValType> {
    setup(MediaSizeName, l, c);
    if !closest {
        for &(kind, name, _, _, v) in api::SIZES {
            if v < 0 {
                continue;
            }
            c.extend([W::LocalGet(0), paper(v, l), W::RefEq, W::If(E)]);
            setup(kind, l, c);
            c.extend([
                W::GlobalGet(l.object_constant(B(kind), name).index),
                W::Return,
                W::End,
            ])
        }
        c.push(W::RefNull(NULL_REF));
        return vec![];
    }
    for i in [0, 1] {
        c.extend([W::LocalGet(i), W::F32Const(0.0.into()), W::F32Le]);
        check(Builtin::IllegalArgumentException, l, c)
    }
    units(2, l, c);
    c.extend([
        paper(4, l),
        W::LocalSet(3),
        W::F32Const(f32::INFINITY.into()),
        W::LocalSet(4),
    ]);
    for &(_, _, x, y, v) in api::SIZES {
        for (i, dimension) in [(0, x), (1, y)] {
            c.extend([
                W::F32Const((dimension as f32).into()),
                W::LocalGet(2),
                W::F32ConvertI32S,
                W::F32Div,
                W::LocalGet(i),
                W::F32Sub,
                W::LocalTee(5),
                W::LocalGet(5),
                W::F32Mul,
            ])
        }
        c.extend([
            W::F32Add,
            W::LocalTee(5),
            W::LocalGet(4),
            W::F32Lt,
            W::If(E),
            W::LocalGet(5),
            W::LocalSet(4),
            paper(v, l),
            W::LocalSet(3),
            W::End,
        ])
    }
    c.push(W::LocalGet(3));
    vec![PAYLOAD, ValType::F32, ValType::F32]
}
fn units<R: Read + Seek>(i: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(i), W::I32Const(1), W::I32LtS]);
    check(Builtin::IllegalArgumentException, l, c)
}
fn convert(res: bool, u: W<'static>, c: &mut Vec<W<'static>>) {
    if res {
        c.extend([
            u.clone(),
            W::I32Const(2),
            W::I32DivS,
            W::I32Add,
            u,
            W::I32DivS,
        ])
    } else {
        c.extend([W::F32ConvertI32S, u, W::F32ConvertI32S, W::F32Div])
    }
}
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let area = m.owner == MediaPrintableArea;
    let res = matches!(m.owner, ResolutionSyntax | PrinterResolution);
    let count = if area { 4 } else { 2 };
    let err = Builtin::IllegalArgumentException;
    match m.name {
        "getMediaSizeForName" | "findMedia" => return Ok(find(m.name == "findMedia", l, c)),
        "<init>" => {
            let float = m.desc.starts_with("(F");
            units(count + 1, l, c);
            for i in 0..count {
                let positive = res || i >= 2;
                c.push(W::LocalGet(i + 1));
                if float {
                    c.extend([
                        W::F32Const(0.0.into()),
                        if positive { W::F32Le } else { W::F32Lt },
                    ])
                } else {
                    c.extend([W::I32Const(positive as i32), W::I32LtS])
                }
                check(err, l, c);
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(i + 1),
                    W::LocalGet(count + 1),
                ]);
                if float {
                    c.extend([
                        W::F32ConvertI32S,
                        W::F32Mul,
                        W::F32Const(0.5.into()),
                        W::F32Add,
                        W::I32TruncSatF32S,
                    ])
                } else {
                    c.push(W::I32Mul)
                }
                c.push(store(class, i))
            }
            if m.owner == MediaSize {
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    if float { W::F32Gt } else { W::I32GtS },
                ]);
                check(err, l, c);
                if m.desc.contains("MediaSizeName;") {
                    put(class, 2, W::LocalGet(4), c)
                }
            }
        }
        "getMediaSizeName" => field(class, 2, 0, c),
        "getXMicrometers" | "getCrossFeedResolutionDphi" => field(class, 0, 0, c),
        "getYMicrometers" | "getFeedResolutionDphi" => field(class, 1, 0, c),
        "equals" | "lessThanOrEquals" => {
            if m.name == "equals" {
                c.push(W::LocalGet(1));
                l.type_test(class, c);
                c.extend([W::I32Eqz, W::If(E), W::I32Const(0), W::Return, W::End])
            } else {
                nonnull(1, l, c)
            }
            for i in 0..count {
                field(class, i, 0, c);
                field(class, i, 1, c);
                c.push(if m.name == "equals" {
                    W::I32Eq
                } else {
                    W::I32LeS
                });
                if i > 0 {
                    c.push(W::I32And)
                }
            }
        }
        "hashCode" => {
            field(class, 0, 0, c);
            if area {
                for (i, v) in [(1, 37), (2, 43), (3, 47)] {
                    field(class, i, 0, c);
                    c.extend([W::I32Const(v), W::I32Mul, W::I32Add])
                }
            } else {
                c.extend([W::I32Const(65535), W::I32And]);
                field(class, 1, 0, c);
                c.extend([W::I32Const(16), W::I32Shl, W::I32Or])
            }
        }
        "toString" => {
            let custom = m.desc != TEXT;
            if custom {
                units(1, l, c)
            }
            let int = res || (!area && !custom);
            let format = W::Call(static_call(
                class,
                Builtin::String,
                "valueOf",
                if int {
                    "(I)Ljava/lang/String;"
                } else {
                    "(F)Ljava/lang/String;"
                },
                l,
            )?);
            for i in 0..count {
                c.push(word(
                    if area {
                        ["(", ",", ")->(", ","][i as usize]
                    } else if i == 0 {
                        ""
                    } else {
                        "x"
                    },
                    l,
                ));
                field(class, i, 0, c);
                if custom || area {
                    convert(
                        res,
                        if custom {
                            W::LocalGet(1)
                        } else {
                            W::I32Const(1000)
                        },
                        c,
                    )
                }
                c.push(format.clone())
            }
            if custom {
                c.extend([
                    W::LocalGet(2),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    word(if area { ")" } else { "" }, l),
                    W::Else,
                    word(if area { ")" } else { " " }, l),
                    W::LocalGet(2),
                    W::Call(l.concatenate_strings(2)),
                    W::End,
                ])
            } else {
                c.push(word(
                    if area {
                        ")mm"
                    } else if res {
                        " dphi"
                    } else {
                        " um"
                    },
                    l,
                ))
            }
            c.push(W::Call(l.concatenate_strings(count * 2 + 1)))
        }
        "getSize" | "getResolution" | "getPrintableArea" => {
            units(1, l, c);
            for i in 0..count {
                field(class, i, 0, c);
                convert(res, W::LocalGet(1), c)
            }
            c.push(W::ArrayNewFixed {
                array_type_index: l.classes.load(if res { "[I" } else { "[F" })?,
                array_size: count,
            })
        }
        n => {
            units(1, l, c);
            field(
                class,
                match n {
                    "getX" | "getCrossFeedResolution" => 0,
                    "getY" | "getFeedResolution" => 1,
                    "getWidth" => 2,
                    "getHeight" => 3,
                    _ => unreachable!(),
                },
                0,
                c,
            );
            convert(res, W::LocalGet(1), c)
        }
    }
    Ok(vec![])
}
