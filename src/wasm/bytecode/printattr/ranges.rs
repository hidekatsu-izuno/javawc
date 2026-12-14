//! A nonnegative interval (lo, hi) fits in a signed long. Sorting these
//! packed pairs orders them lexicographically, so a single forward pass can
//! coalesce adjacent or overlapping ranges without enumerating their members.
use super::*;
const RANGES: u32 = 3;
const INDEX: u32 = 4;
const COUNT: u32 = 5;
const LO: u32 = 6;
const HI: u32 = 7;
const START: u32 = 8;
const END: u32 = 9;
const ROW: u32 = 10;
const OUT: u32 = 11;
const KEY: u32 = 12;
const ARRAYS: &str = "java/util/Arrays";
fn pack(a: u32, lo: u32, hi: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(RANGES),
        cast(a),
        W::LocalGet(COUNT),
        W::LocalGet(lo),
        W::I64ExtendI32U,
        W::I64Const(32),
        W::I64Shl,
        W::LocalGet(hi),
        W::I64ExtendI32U,
        W::I64Or,
        W::ArraySet(a),
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(COUNT),
    ])
}
fn begin(a: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(INDEX),
        W::LocalGet(RANGES),
        cast(a),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
    ])
}
fn unpack(a: u32, c: &mut Vec<W<'static>>) {
    for i in [LO, HI] {
        c.extend([
            W::LocalGet(RANGES),
            cast(a),
            W::LocalGet(INDEX),
            W::ArrayGet(a),
        ]);
        if i == LO {
            c.extend([W::I64Const(32), W::I64ShrU])
        }
        c.extend([W::I32WrapI64, W::LocalSet(i)])
    }
}
fn end(c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ])
}
fn split<R: Read + Seek>(
    delimiter: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        word(delimiter, l),
        W::I32Const(-1),
        call(
            Builtin::String,
            "split",
            "(Ljava/lang/String;I)[Ljava/lang/String;",
            l,
        )?,
    ]);
    Ok(())
}
fn init_ranges<R: Read + Seek>(
    m: Method,
    class: u32,
    a: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let positive = matches!(m.owner, CopiesSupported | NumberUpSupported | PageRanges);
    let strict = m.owner != SetOfIntegerSyntax;
    let err = Builtin::IllegalArgumentException;
    if m.desc.starts_with("(I") {
        c.extend([
            W::LocalGet(1),
            W::LocalSet(LO),
            W::LocalGet(if m.desc == "(I)V" { 1 } else { 2 }),
            W::LocalSet(HI),
            W::LocalGet(LO),
            W::LocalGet(HI),
            W::I32LeS,
            W::If(E),
            W::LocalGet(LO),
            W::I32Const(positive as i32),
            W::I32LtS,
        ]);
        check(err, l, c);
        c.extend([W::I32Const(1), W::ArrayNewDefault(a), W::LocalSet(RANGES)]);
        pack(a, LO, HI, c);
        c.push(W::Else);
        if strict {
            throw(err, l, c)
        } else {
            c.extend([W::I32Const(0), W::ArrayNewDefault(a), W::LocalSet(RANGES)])
        }
        c.push(W::End);
        put(class, 0, W::LocalGet(RANGES), c);
        return Ok(());
    }
    if strict {
        nonnull(1, l, c)
    } else {
        c.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::If(E),
            W::LocalGet(0),
            cast(class),
            W::I32Const(0),
            W::ArrayNewDefault(a),
            store(class, 0),
            W::Return,
            W::End,
        ])
    }
    let text = m.desc.starts_with("(Ljava");
    let strings = l.classes.load("[Ljava/lang/String;")?;
    let rows = if text {
        strings
    } else {
        l.classes.load("[[I")?
    };
    let pair = if text { strings } else { l.classes.load("[I")? };
    if text {
        c.push(W::LocalGet(1));
        split(",", l, c)?;
        c.push(W::LocalSet(1))
    }
    c.extend([
        W::LocalGet(1),
        cast(rows),
        W::ArrayLen,
        W::ArrayNewDefault(a),
        W::LocalSet(RANGES),
    ]);
    begin(a, c);
    c.extend([
        W::LocalGet(1),
        cast(rows),
        W::LocalGet(INDEX),
        W::ArrayGet(rows),
    ]);
    if text {
        split("[-:]", l, c)?
    }
    c.push(W::LocalSet(ROW));
    nonnull(ROW, l, c);
    c.extend([
        W::LocalGet(ROW),
        cast(pair),
        W::ArrayLen,
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(KEY),
        W::I32Const(1),
        W::I32GtU,
    ]);
    check(err, l, c);
    for i in [LO, HI] {
        c.extend([
            W::LocalGet(ROW),
            cast(pair),
            if i == LO {
                W::I32Const(0)
            } else {
                W::LocalGet(KEY)
            },
            W::ArrayGet(pair),
        ]);
        if text {
            c.extend([
                call(Builtin::String, "trim", TEXT, l)?,
                W::Call(static_call(
                    class,
                    contract("java/lang/Integer"),
                    "parseInt",
                    "(Ljava/lang/String;)I",
                    l,
                )?),
            ])
        }
        c.push(W::LocalSet(i))
    }
    c.extend([
        W::LocalGet(LO),
        W::LocalGet(HI),
        W::I32LeS,
        W::If(E),
        W::LocalGet(LO),
        W::I32Const(positive as i32),
        W::I32LtS,
    ]);
    check(err, l, c);
    pack(a, LO, HI, c);
    c.extend([
        W::Else,
        W::LocalGet(RANGES),
        cast(a),
        W::LocalGet(COUNT),
        W::I64Const(-1),
        W::ArraySet(a),
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(COUNT),
        W::End,
    ]);
    end(c);
    c.extend([
        W::LocalGet(RANGES),
        W::Call(static_call(class, contract(ARRAYS), "sort", "([J)V", l)?),
        W::I32Const(0),
        W::LocalSet(COUNT),
        W::I32Const(-1),
        W::LocalSet(END),
    ]);
    begin(a, c);
    unpack(a, c);
    c.extend([
        W::LocalGet(LO),
        W::I32Const(0),
        W::I32GeS,
        W::If(E),
        W::LocalGet(END),
        W::I32Const(0),
        W::I32LtS,
        W::If(E),
        W::LocalGet(LO),
        W::LocalSet(START),
        W::LocalGet(HI),
        W::LocalSet(END),
        W::Else,
        W::LocalGet(LO),
        W::I32Const(1),
        W::I32Sub,
        W::LocalGet(END),
        W::I32GtS,
        W::If(E),
    ]);
    pack(a, START, END, c);
    c.extend([
        W::LocalGet(LO),
        W::LocalSet(START),
        W::End,
        W::LocalGet(HI),
        W::LocalGet(END),
        W::I32GtS,
        W::If(E),
        W::LocalGet(HI),
        W::LocalSet(END),
        W::End,
        W::End,
        W::End,
    ]);
    end(c);
    c.extend([W::LocalGet(END), W::I32Const(0), W::I32GeS, W::If(E)]);
    pack(a, START, END, c);
    c.push(W::End);
    if strict {
        c.extend([W::LocalGet(COUNT), W::I32Eqz]);
        check(err, l, c)
    }
    c.extend([
        W::LocalGet(COUNT),
        W::ArrayNewDefault(a),
        W::LocalTee(OUT),
        cast(a),
        W::I32Const(0),
        W::LocalGet(RANGES),
        cast(a),
        W::I32Const(0),
        W::LocalGet(COUNT),
        W::ArrayCopy {
            array_type_index_src: a,
            array_type_index_dst: a,
        },
    ]);
    put(class, 0, W::LocalGet(OUT), c);
    Ok(())
}
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let a = l.classes.load("[J")?;
    let mut locals = vec![PAYLOAD; 2 - l.signature(m.desc)?.params.len()];
    locals.extend([PAYLOAD, INT, INT, INT, INT, INT, INT, PAYLOAD, PAYLOAD, INT]);
    if m.name == "<init>" {
        init_ranges(m, class, a, l, c)?;
        return Ok(locals);
    }
    if m.name == "equals" {
        c.push(W::LocalGet(1));
        l.type_test(class, c);
        c.push(W::If(BlockType::Result(INT)));
        field(class, 0, 0, c);
        field(class, 0, 1, c);
        c.extend([
            W::Call(static_call(
                class,
                contract(ARRAYS),
                "equals",
                "([J[J)Z",
                l,
            )?),
            W::Else,
            W::I32Const(0),
            W::End,
        ]);
        return Ok(locals);
    }
    field(class, 0, 0, c);
    c.push(W::LocalSet(RANGES));
    let rows = l.classes.load("[[I")?;
    match m.name {
        "getMembers" => c.extend([
            W::LocalGet(RANGES),
            cast(a),
            W::ArrayLen,
            W::ArrayNewDefault(rows),
            W::LocalSet(OUT),
        ]),
        "toString" => c.extend([word("", l), W::LocalSet(OUT)]),
        "contains" | "next" => {
            if m.desc.starts_with("(L") {
                nonnull(1, l, c);
                c.extend([
                    W::LocalGet(1),
                    call(B(IntegerSyntax), "getValue", "()I", l)?,
                ])
            } else {
                c.push(W::LocalGet(1))
            }
            c.push(W::LocalSet(KEY))
        }
        _ => {}
    }
    begin(a, c);
    unpack(a, c);
    match m.name {
        "getMembers" => c.extend([
            W::LocalGet(OUT),
            cast(rows),
            W::LocalGet(INDEX),
            W::LocalGet(LO),
            W::LocalGet(HI),
            W::ArrayNewFixed {
                array_type_index: l.classes.load("[I")?,
                array_size: 2,
            },
            W::ArraySet(rows),
        ]),
        "toString" => {
            let int = W::Call(static_call(
                class,
                Builtin::String,
                "valueOf",
                "(I)Ljava/lang/String;",
                l,
            )?);
            c.extend([
                W::LocalGet(OUT),
                W::LocalGet(INDEX),
                W::If(BlockType::Result(PAYLOAD)),
                word(",", l),
                W::Else,
                word("", l),
                W::End,
                W::LocalGet(LO),
                int.clone(),
                W::LocalGet(HI),
                W::LocalGet(LO),
                W::I32Eq,
                W::If(BlockType::Result(PAYLOAD)),
                word("", l),
                W::Else,
                word("-", l),
                W::LocalGet(HI),
                int,
                W::Call(l.concatenate_strings(2)),
                W::End,
                W::Call(l.concatenate_strings(4)),
                W::LocalSet(OUT),
            ])
        }
        "contains" => c.extend([
            W::LocalGet(KEY),
            W::LocalGet(LO),
            W::I32GeS,
            W::LocalGet(KEY),
            W::LocalGet(HI),
            W::I32LeS,
            W::I32And,
            W::If(E),
            W::I32Const(1),
            W::Return,
            W::End,
        ]),
        "next" => c.extend([
            W::LocalGet(KEY),
            W::LocalGet(LO),
            W::I32LtS,
            W::If(E),
            W::LocalGet(LO),
            W::Return,
            W::End,
            W::LocalGet(KEY),
            W::LocalGet(HI),
            W::I32LtS,
            W::If(E),
            W::LocalGet(KEY),
            W::I32Const(1),
            W::I32Add,
            W::Return,
            W::End,
        ]),
        "hashCode" => c.extend([
            W::LocalGet(COUNT),
            W::LocalGet(LO),
            W::I32Add,
            W::LocalGet(HI),
            W::I32Add,
            W::LocalSet(COUNT),
        ]),
        _ => unreachable!(),
    }
    end(c);
    c.push(match m.name {
        "contains" => W::I32Const(0),
        "next" => W::I32Const(-1),
        "hashCode" => W::LocalGet(COUNT),
        _ => W::LocalGet(OUT),
    });
    Ok(locals)
}
