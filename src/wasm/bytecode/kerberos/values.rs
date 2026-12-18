use super::*;
pub(super) fn emit<Rd: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<Rd>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match (m.owner, m.name) {
        (KerberosPrincipal, "<init>") => {
            nonnull(1, l, c);
            let ty = || {
                if m.desc.contains(";I") {
                    W::LocalGet(2)
                } else {
                    W::I32Const(1)
                }
            };
            for op in 0..2 {
                start(class, c);
                normalize(op, Some(1), ty(), l, c)?;
                c.push(store(class, op as u32))
            }
            set(class, 2, ty(), c)
        }
        (KerberosPrincipal, "getRealm") => field(class, 1, 0, c),
        (KerberosPrincipal, "getNameType") => field(class, 2, 0, c),
        (KerberosPrincipal, _) => field(class, 0, 0, c),
        (KeyTab, "getInstance" | "getUnboundInstance") => {
            let principal = m.desc.contains("KerberosPrincipal;");
            let file = m.desc.contains("File;");
            if principal {
                nonnull(0, l, c)
            }
            if file {
                nonnull(principal as u32, l, c)
            }
            c.extend([
                if file {
                    W::LocalGet(principal as u32)
                } else {
                    NIL
                },
                if principal { W::LocalGet(0) } else { NIL },
                W::I32Const((m.name == "getInstance") as i32),
                W::StructNew(l.builtin_instance(Builtin::Kerberos(KeyTab))),
            ])
        }
        (KeyTab, "isBound") => field(class, 2, 0, c),
        (KeyTab, "getPrincipal") => field(class, 1, 0, c),
        (KeyTab, "exists" | "getKeys") => {
            let keys = m.name == "getKeys";
            let array = l
                .classes
                .load("[Ljavax/security/auth/kerberos/KerberosKey;")?;
            if keys {
                nonnull(1, l, c);
                field(class, 1, 0, c);
                c.extend([
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                ]);
                field(class, 1, 0, c);
                c.extend([
                    W::Call(virtual_call(P, "equals", "(Ljava/lang/Object;)Z", l)?),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::ArrayNewDefault(array),
                    W::Return,
                    W::End,
                    W::End,
                ]);
            }
            // Explicit paths and Java properties come from this guest.
            // Cache default resolution only on the runtime's first lookup.
            field(class, 0, 0, c);
            c.extend([W::RefIsNull, W::If(BlockType::Result(R)), NIL, W::Else]);
            field(class, 0, 0, c);
            c.extend([
                W::Call(virtual_call(Builtin::File, "getPath", TEXT, l)?),
                W::End,
            ]);
            let property = static_call(
                class,
                Builtin::System,
                "getProperty",
                "(Ljava/lang/String;)Ljava/lang/String;",
                l,
            )?;
            for key in [
                "java.security.krb5.conf",
                "user.home",
                "user.dir",
                "java.home",
                "jdk.security.krb5.name.case.sensitive",
            ] {
                c.extend([lit(key, l), W::Call(property)]);
            }
            c.extend([
                W::ArrayNewFixed {
                    array_type_index: l.classes.load("[Ljava/lang/String;")?,
                    array_size: 6,
                },
                if keys { W::LocalGet(1) } else { NIL },
                W::RefCastNullable(HeapType::Concrete(l.builtin_instance(P))),
                W::I32Const(0),
                W::ArrayNewDefault(l.classes.load("[B")?),
                W::StructNewDefault(l.builtin_instance(Builtin::Kerberos(KerberosKey))),
                W::I32Const(0),
                W::ArrayNewDefault(array),
                W::I32Const(i32::from(l.classes.target_release())),
                W::Call(l.import(Import::KerberosTab)),
            ]);
            if keys {
                c.push(W::Drop);
            } else {
                c.extend([W::LocalSet(1), W::Drop, W::LocalGet(1)]);
                return Ok(vec![I]);
            }
        }
        (KeyTab, "toString") => {
            for (i, b, default) in [(0, Builtin::File, "Default keytab"), (1, P, "someone")] {
                field(class, i, 0, c);
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Result(R)),
                    lit(default, l),
                    W::Else,
                ]);
                field(class, i, 0, c);
                c.extend([W::Call(virtual_call(b, "toString", TEXT, l)?), W::End]);
                if i == 0 {
                    c.push(W::LocalSet(1));
                    field(class, 2, 0, c);
                    c.extend([
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::LocalGet(1),
                        W::Return,
                        W::End,
                        W::LocalGet(1),
                        lit(" for ", l),
                    ])
                }
            }
            c.push(W::Call(l.concatenate_strings(3)));
            return Ok(vec![R]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Object,
    Int,
    Bytes,
    Flags,
    Addresses,
}
pub(super) fn compare<Rd: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<Rd>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use Kind::*;
    let (seed, factor, parts): (i32, i32, &[(u32, Kind)]) = match m.owner {
        KerberosPrincipal => (0, 1, &[(0, Object)]),
        KerberosKey => (17, 37, &[(0, Bytes), (2, Int), (3, Object), (4, Int)]),
        EncryptionKey => (17, 37, &[(0, Bytes), (2, Int)]),
        KerberosCredMessage => (1, 31, &[(2, Object), (3, Object), (0, Bytes)]),
        KerberosTicket => (
            17,
            37,
            &[
                (0, Bytes),
                (9, Object),
                (2, Object),
                (3, Object),
                (4, Bytes),
                (5, Int),
                (7, Object),
                (8, Object),
                (10, Object),
                (11, Addresses),
                (6, Flags),
            ],
        ),
        ServicePermission => (0, 1, &[(0, Object), (2, Int)]),
        DelegationPermission => (1, 31, &[(4, Object), (5, Object)]),
        KeyTab => (1, 31, &[(0, Object), (1, Object), (2, Int)]),
    };
    let hash = m.name == "hashCode";
    let secret = matches!(
        m.owner,
        KerberosKey | EncryptionKey | KerberosCredMessage | KerberosTicket
    );
    if !hash {
        c.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::RefEq,
            W::If(BlockType::Empty),
            W::I32Const(1),
            W::Return,
            W::End,
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(class)),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ])
    }
    if secret {
        field(class, 1, 0, c);
        if !hash {
            field(class, 1, 1, c);
            c.push(W::I32Or)
        }
        c.extend([
            W::If(BlockType::Empty),
            W::I32Const(if hash {
                if m.owner == KerberosCredMessage {
                    -1
                } else {
                    17
                }
            } else {
                0
            }),
            W::Return,
            W::End,
        ])
    }
    c.push(W::I32Const(if hash { seed } else { 1 }));
    for &(i, k) in parts {
        // The ticket hashes the session key as a single KeyImpl component.
        if hash && m.owner == KerberosTicket && matches!(i, 4 | 5) {
            if i == 4 {
                c.extend([W::I32Const(factor), W::I32Mul, W::I32Const(17 * 37)]);
                field(class, 4, 0, c);
                c.extend([
                    W::Call(static_call(class, ARRAYS, "hashCode", "([B)I", l)?),
                    W::I32Add,
                    W::I32Const(37),
                    W::I32Mul,
                ]);
                field(class, 5, 0, c);
                c.extend([W::I32Add, W::I32Add]);
            }
            continue;
        }
        let skip = hash
            && ((m.owner == KerberosKey && i == 3)
                || (m.owner == KerberosTicket && matches!(i, 7 | 8 | 10)));
        if skip {
            c.push(W::LocalSet(1));
            field(class, i, 0, c);
            c.extend([
                W::RefIsNull,
                W::If(BlockType::Result(I)),
                W::LocalGet(1),
                W::Else,
                W::LocalGet(1),
            ])
        }
        if hash {
            c.extend([W::I32Const(factor), W::I32Mul])
        }
        field(class, i, 0, c);
        if !hash {
            field(class, i, 1, c)
        }
        if k == Int {
            if !hash {
                c.push(W::I32Eq)
            } else if m.owner == KeyTab {
                c.extend([
                    W::If(BlockType::Result(I)),
                    W::I32Const(1231),
                    W::Else,
                    W::I32Const(1237),
                    W::End,
                ])
            }
        } else {
            let arg = match k {
                Object => "Ljava/lang/Object;",
                Bytes => "[B",
                Flags => "[Z",
                Addresses => "[Ljava/lang/Object;",
                Int => unreachable!(),
            };
            let (name, desc) = if hash {
                ("hashCode", format!("({arg})I"))
            } else {
                ("equals", format!("({arg}{arg})Z"))
            };
            c.push(W::Call(static_call(
                class,
                if k == Object {
                    Builtin::Objects
                } else {
                    ARRAYS
                },
                name,
                &desc,
                l,
            )?))
        }
        c.push(if !hash {
            W::I32And
        } else if m.owner == ServicePermission && i == 2 {
            W::I32Xor
        } else {
            W::I32Add
        });
        if skip {
            c.push(W::End)
        }
    }
    Ok(if hash { vec![I] } else { vec![] })
}
