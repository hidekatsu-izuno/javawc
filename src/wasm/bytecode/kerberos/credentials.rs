use super::*;
pub(super) fn emit<Rd: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<Rd>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if m.name == "<init>" {
        let bytes = l.classes.load("[B")?;
        if m.desc.contains("[C") {
            nonnull(2, l, c);
            c.extend([
                W::LocalGet(3),
                W::RefIsNull,
                W::If(BlockType::Empty),
                lit("AES128", l),
                W::LocalSet(3),
                W::End,
            ]);
            normalize(6, Some(3), W::I32Const(0), l, c)?;
            c.extend([
                W::Call(static_call(
                    class,
                    Builtin::Wrapper(Primitive::Int),
                    "parseInt",
                    "(Ljava/lang/String;)I",
                    l,
                )?),
                W::LocalSet(4),
            ]);
            c.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Result(R)),
                lit("", l),
                W::Else,
            ]);
            field(l.classes.load_builtin(P), 0, 1, c);
            c.extend([W::End, W::LocalSet(5)]);
            let chars = l.classes.load("[C")?;
            start(class, c);
            c.push(W::Block(BlockType::Result(R)));
            c.extend(standard::text(5, l.runtime_string(), chars));
            c.extend([
                W::LocalGet(2),
                cast(chars),
                W::LocalGet(4),
                W::I32Const(0),
                W::ArrayNewDefault(bytes),
                W::Call(l.import(Import::KerberosDerive)),
                W::BrOnNonNull(0),
            ]);
            throw(INVALID, l, c);
            c.extend([W::End, store(class, 0)]);
            set(class, 2, W::LocalGet(4), c);
            set(class, 3, W::LocalGet(1), c);
            return Ok(vec![I, R]);
        }
        let (src, tmp) = match m.owner {
            KerberosCredMessage => {
                for i in [1, 2] {
                    nonnull(i, l, c);
                    set(class, i + 1, W::LocalGet(i), c)
                }
                (3, 4)
            }
            KerberosKey => {
                set(class, 2, W::LocalGet(3), c);
                set(class, 3, W::LocalGet(1), c);
                set(class, 4, W::LocalGet(4), c);
                (2, 5)
            }
            EncryptionKey => {
                set(class, 2, W::LocalGet(2), c);
                (1, 3)
            }
            _ => unreachable!(),
        };
        nonnull(src, l, c);
        crypto::clone_array(bytes, src, tmp, tmp + 1, false, c);
        set(class, 0, W::LocalGet(tmp), c);
        return Ok(vec![R, I]);
    }
    valid(class, l, c);
    match m.name {
        "getPrincipal" | "getRecipient" => field(class, 3, 0, c),
        "getSender" | "getKeyType" => field(class, 2, 0, c),
        "getVersionNumber" => field(class, 4, 0, c),
        "getAlgorithm" => {
            field(class, 2, 0, c);
            c.push(W::LocalSet(1));
            normalize(5, None, W::LocalGet(1), l, c)?;
            return Ok(vec![I]);
        }
        "getFormat" => c.push(lit("RAW", l)),
        _ => unreachable!(),
    }
    Ok(vec![])
}

pub(super) fn common<Rd: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<Rd>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bytes = l.classes.load("[B")?;
    match m.name {
        "getEncoded" => {
            valid(class, l, c);
            field(class, 0, 0, c);
            c.push(W::LocalSet(1));
            crypto::clone_array(bytes, 1, 2, 3, false, c);
            c.push(W::LocalGet(2));
            return Ok(vec![R, R, I]);
        }
        "isDestroyed" => field(class, 1, 0, c),
        "destroy" => {
            field(class, 1, 0, c);
            c.extend([W::If(BlockType::Empty), W::Return, W::End]);
            for i in [0, 4] {
                if i == 4 && m.owner != KerberosTicket {
                    continue;
                }
                field(class, i, 0, c);
                c.extend([cast(bytes), W::I32Const(0), W::I32Const(0)]);
                field(class, i, 0, c);
                c.extend([cast(bytes), W::ArrayLen, W::ArrayFill(bytes)])
            }
            for &i in match m.owner {
                KerberosKey => &[3][..],
                KerberosTicket => &[2, 3, 6, 7, 8, 9, 10, 11],
                KerberosCredMessage => &[2, 3],
                _ => &[],
            } {
                set(class, i, NIL, c)
            }
            set(class, 1, W::I32Const(1), c)
        }
        "toString" => {
            field(class, 1, 0, c);
            c.extend([
                W::If(BlockType::Empty),
                lit(
                    &format!("Destroyed {}", m.owner.name().rsplit('/').next().unwrap()),
                    l,
                ),
                W::Return,
                W::End,
            ]);
            if m.owner == KerberosKey || m.owner == EncryptionKey {
                let k = m.owner == KerberosKey;
                if k {
                    c.push(lit("KerberosKey: principal ", l));
                    field(class, 3, 0, c);
                    c.extend([
                        W::Call(static_call(
                            class,
                            Builtin::String,
                            "valueOf",
                            "(Ljava/lang/Object;)Ljava/lang/String;",
                            l,
                        )?),
                        lit(", version ", l),
                    ]);
                    field(class, 4, 0, c);
                    c.extend([int_string(class, l)?, lit(", key keyType=", l)]);
                } else {
                    c.push(lit("EncryptionKey: keyType=", l))
                }
                field(class, 2, 0, c);
                c.extend([int_string(class, l)?, lit(", ", l)]);
                field(class, 0, 0, c);
                c.extend([
                    cast(bytes),
                    W::ArrayLen,
                    int_string(class, l)?,
                    lit("-byte key", l),
                    W::Call(l.concatenate_strings(if k { 9 } else { 5 })),
                ]);
            } else {
                let msg = m.owner == KerberosCredMessage;
                c.push(lit(
                    if msg {
                        "KRB_CRED from "
                    } else {
                        "Ticket\nClient Principal = "
                    },
                    l,
                ));
                field(class, 2, 0, c);
                c.extend([
                    W::Call(virtual_call(P, "getName", TEXT, l)?),
                    lit(if msg { " to " } else { "\nServer Principal = " }, l),
                ]);
                field(class, 3, 0, c);
                c.extend([
                    W::Call(virtual_call(P, "getName", TEXT, l)?),
                    W::Call(l.concatenate_strings(4)),
                ])
            }
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
