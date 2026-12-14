use super::*;
fn range<R: Read + Seek>(
    min: W<'static>,
    max: W<'static>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend([
        W::LocalGet(1),
        min,
        W::I32LtS,
        W::LocalGet(1),
        max,
        W::I32GtS,
        W::I32Or,
    ]);
    check(Builtin::IllegalArgumentException, l, c)
}
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let kind = m.owner;
    let base = match kind.parent() {
        B(k) => k,
        _ => kind,
    };
    if matches!(base, EnumSyntax | Media) {
        return enumeration(m, class, l, c);
    }
    let ty = l.classes.load_builtin(B(base));
    match m.name {
        "<init>" => {
            if base == IntegerSyntax {
                if kind != base {
                    let (a, b) = kind.limits();
                    range(W::I32Const(a), W::I32Const(b), l, c)
                } else if m.desc == "(III)V" {
                    range(W::LocalGet(2), W::LocalGet(3), l, c)
                }
            } else {
                nonnull(1, l, c)
            }
            put(class, 0, W::LocalGet(1), c);
            if base == TextSyntax {
                let locale = contract("java/util/Locale");
                c.extend([
                    W::LocalGet(2),
                    W::RefIsNull,
                    W::If(E),
                    W::Call(static_call(
                        class,
                        locale,
                        "getDefault",
                        "()Ljava/util/Locale;",
                        l,
                    )?),
                    W::LocalSet(2),
                    W::End,
                ]);
                put(class, 1, W::LocalGet(2), c);
            }
        }
        "equals" => {
            c.push(W::LocalGet(1));
            l.type_test(class, c);
            c.extend([W::I32Eqz, W::If(E), W::I32Const(0), W::Return, W::End]);
            for i in 0..if base == TextSyntax { 2 } else { 1 } {
                field(ty, i, 0, c);
                field(ty, i, 1, c);
                c.push(if base == IntegerSyntax {
                    W::I32Eq
                } else {
                    call(Builtin::Object, "equals", EQUALS, l)?
                });
                if i != 0 {
                    c.push(W::I32And)
                }
            }
        }
        "getValue" | "getLocale" | "getURI" => {
            field(class, (m.name == "getLocale") as u32, 0, c);
            if base == DateTimeSyntax {
                c.push(call(
                    contract("java/util/Date"),
                    "clone",
                    "()Ljava/lang/Object;",
                    l,
                )?)
            }
        }
        "hashCode" => {
            field(class, 0, 0, c);
            if base != IntegerSyntax {
                let h = call(Builtin::Object, "hashCode", "()I", l)?;
                c.push(h.clone());
                if base == TextSyntax {
                    field(class, 1, 0, c);
                    c.extend([h, W::I32Xor])
                }
            }
        }
        "toString" => {
            field(class, 0, 0, c);
            if base == IntegerSyntax {
                c.push(W::Call(static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    "(I)Ljava/lang/String;",
                    l,
                )?))
            } else if base != TextSyntax {
                c.push(call(Builtin::Object, "toString", TEXT, l)?)
            }
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
fn enumeration<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let table = m.owner.enumeration();
    let offset = table.iter().map(|x| x.1).min().unwrap_or(0);
    match m.name {
        "<init>" => put(class, 0, W::LocalGet(1), c),
        "getValue" | "hashCode" => field(class, 0, 0, c),
        "clone" => c.push(W::LocalGet(0)),
        "equals" => {
            c.push(W::LocalGet(1));
            l.type_test(class, c);
            c.push(W::If(BlockType::Result(INT)));
            field(class, 0, 0, c);
            field(class, 0, 1, c);
            c.extend([W::I32Eq, W::Else, W::I32Const(0), W::End])
        }
        "getOffset" => c.push(W::I32Const(offset)),
        "getStringTable" | "getEnumValueTable" => {
            if table.is_empty() {
                c.push(W::RefNull(NULL_REF));
                return Ok(vec![]);
            }
            let count = table.iter().map(|x| x.1).max().unwrap() - offset + 1;
            for i in offset..offset + count {
                c.push(
                    if let Some(&(name, _, text)) = table.iter().find(|x| x.1 == i) {
                        if m.name == "getStringTable" {
                            word(text, l)
                        } else {
                            W::GlobalGet(l.object_constant(B(m.owner), name).index)
                        }
                    } else {
                        W::RefNull(NULL_REF)
                    },
                )
            }
            c.push(W::ArrayNewFixed {
                array_type_index: l.classes.load(&m.desc[2..])?,
                array_size: count as u32,
            })
        }
        "toString" | "readResolve" => {
            let text = m.name == "toString";
            let (getter, array) = if text {
                ("getStringTable", "[Ljava/lang/String;")
            } else {
                ("getEnumValueTable", "[Ljavax/print/attribute/EnumSyntax;")
            };
            let array_type = l.classes.load(array)?;
            for (name, desc, index) in [
                (getter, format!("(){array}"), 1),
                ("getOffset", "()I".to_owned(), 2),
            ] {
                let target = MethodRef {
                    class: EnumSyntax.name().into(),
                    name: name.into(),
                    descriptor: desc,
                };
                c.extend([
                    W::LocalGet(0),
                    W::Call(l.virtual_call(class, &target, false)?.0),
                    W::LocalSet(index),
                ])
            }
            field(class, 0, 0, c);
            c.extend([
                W::LocalGet(2),
                W::I32Sub,
                W::LocalSet(2),
                W::LocalGet(1),
                W::RefIsNull,
                W::I32Eqz,
                W::If(E),
                W::LocalGet(2),
                W::LocalGet(1),
                cast(array_type),
                W::ArrayLen,
                W::I32LtU,
                W::If(E),
                W::LocalGet(1),
                cast(array_type),
                W::LocalGet(2),
                W::ArrayGet(array_type),
                W::LocalTee(1),
                W::RefIsNull,
                W::I32Eqz,
                W::If(E),
                W::LocalGet(1),
                W::Return,
                W::End,
                W::End,
                W::End,
            ]);
            if text {
                field(class, 0, 0, c);
                c.push(W::Call(static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    "(I)Ljava/lang/String;",
                    l,
                )?))
            } else {
                throw(contract("java/io/InvalidObjectException"), l, c)
            }
            return Ok(vec![PAYLOAD, INT]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
