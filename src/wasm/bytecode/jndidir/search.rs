use super::*;
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match (m.owner, m.name) {
        (SearchControls, "<init>") => {
            if m.desc == "()V" {
                put(class, 0, W::I32Const(1), c)
            } else {
                for i in 0..6 {
                    put(class, i, W::LocalGet(i + 1), c)
                }
            }
        }
        (SearchControls, n) => {
            let i = match &n[3..] {
                "SearchScope" => 0,
                "CountLimit" => 1,
                "TimeLimit" => 2,
                "ReturningAttributes" => 3,
                "ReturningObjFlag" => 4,
                "DerefLinkFlag" => 5,
                _ => unreachable!(),
            };
            if n.starts_with("set") {
                put(class, i, W::LocalGet(1), c)
            } else {
                field(class, i, 0, c)
            }
        }
        (ModificationItem, "<init>") => {
            c.extend([
                W::LocalGet(1),
                W::I32Const(1),
                W::I32Sub,
                W::I32Const(2),
                W::I32GtU,
                W::LocalGet(2),
                W::RefIsNull,
                W::I32Or,
            ]);
            check(Builtin::IllegalArgumentException, l, c);
            put(class, 0, W::LocalGet(1), c);
            put(class, 1, W::LocalGet(2), c)
        }
        (ModificationItem, "getModificationOp") => field(class, 0, 0, c),
        (ModificationItem, "getAttribute") => field(class, 1, 0, c),
        (ModificationItem, "toString") => {
            for (i, s) in [(1, "Add attribute: "), (2, "Replace attribute: ")] {
                field(class, 0, 0, c);
                c.extend([
                    W::I32Const(i),
                    W::I32Eq,
                    W::If(BlockType::Result(PAYLOAD)),
                    word(s, l),
                    W::Else,
                ])
            }
            c.extend([word("Remove attribute: ", l), W::End, W::End]);
            field(class, 1, 0, c);
            c.extend([object(l)?, W::Call(l.concatenate_strings(2))])
        }
        (SearchResult, "<init>") => {
            let attributes = if m.desc.matches("Ljava/lang/String;").count() == 2 {
                4
            } else {
                3
            };
            c.push(W::LocalGet(0));
            for i in 1..attributes {
                c.push(W::LocalGet(i))
            }
            if m.desc.ends_with("Z)V") {
                c.push(W::LocalGet(attributes + 1))
            }
            c.push(init(
                class,
                SearchResult.parent(),
                &m.desc.replace("Ljavax/naming/directory/Attributes;", ""),
                l,
            )?);
            put(class, 5, W::LocalGet(attributes), c)
        }
        (SearchResult, "getAttributes") => field(class, 5, 0, c),
        (SearchResult, "setAttributes") => put(class, 5, W::LocalGet(1), c),
        (SearchResult, "toString") => {
            let call = l
                .special_call(
                    class,
                    &MethodRef {
                        class: SearchResult.parent().name().into(),
                        name: "toString".into(),
                        descriptor: TEXT.into(),
                    },
                    false,
                )?
                .0;
            c.extend([W::LocalGet(0), W::Call(call), word(":", l)]);
            field(class, 5, 0, c);
            c.push(W::LocalSet(1));
            concat::object_string(1, l, c)?;
            c.push(W::Call(l.concatenate_strings(3)));
            return Ok(vec![PAYLOAD]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
