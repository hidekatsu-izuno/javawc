use super::*;
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let a = l.classes.load("[Ljava/lang/constant/ConstantDesc;")?;
    match m.name {
        "invocationName" => field(class, 1, 0, c),
        "invocationType" => field(class, 2, 0, c),
        "bootstrapMethod" => field(class, 0, 0, c),
        "bootstrapArgs" => {
            field(class, 3, 0, c);
            c.push(W::LocalSet(1));
            crypto::clone_array(a, 1, 2, 3, false, c);
            c.push(W::LocalGet(2));
            return Ok(vec![PAYLOAD, PAYLOAD, INT]);
        }
        "of" | "withArgs" | "withNameAndType" => {
            let ctor = m.name == "of";
            let args = m.desc.contains("[L");
            let named = m.desc.contains("Ljava/lang/String;");
            let param = if ctor {
                if args {
                    4
                } else if named {
                    3
                } else {
                    2
                }
            } else if args {
                2
            } else {
                3
            };
            for i in 0..param {
                nonnull(i, l, c)
            }
            if ctor {
                c.push(W::LocalGet(0))
            } else {
                field(class, 0, 0, c)
            }
            if named {
                c.extend([W::LocalGet(1), W::LocalGet(2)])
            } else if ctor {
                c.extend([W::Call(concat::word("_", l)), W::LocalGet(1)])
            } else {
                field(class, 1, 0, c);
                field(class, 2, 0, c)
            }
            if args {
                crypto::clone_array(a, param - 1, param, param + 1, false, c);
                c.push(W::LocalGet(param))
            } else if ctor {
                c.extend([W::I32Const(0), W::ArrayNewDefault(a)])
            } else {
                field(class, 3, 0, c)
            }
            c.push(W::StructNew(class));
            return Ok(vec![PAYLOAD, INT]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
