//! Ticket fields are copied in both directions. Renewal needs a KDC.
use super::*;
const REFRESH_FAILED: Builtin = Builtin::Auth(super::super::auth::Class::RefreshFailed);

pub(super) fn emit<Rd: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<Rd>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let flags = l.classes.load("[Z")?;
    match m.name {
        "<init>" => {
            for i in [4, 1, 2, 3, 9] {
                c.extend([W::LocalGet(i), W::RefIsNull]);
                reject(INVALID, l, c)
            }
            for i in [2, 3, 5] {
                set(class, i, W::LocalGet(i), c)
            }
            for (index, src, desc) in [(0, 1, "[B"), (4, 4, "[B"), (11, 11, A)] {
                c.extend([NIL, W::LocalSet(12)]);
                crypto::clone_array(l.classes.load(desc)?, src, 12, 13, index == 11, c);
                set(class, index, W::LocalGet(12), c)
            }
            c.extend([
                W::LocalGet(6),
                W::RefIsNull,
                W::If(BlockType::Result(I)),
                W::I32Const(0),
                W::Else,
                W::LocalGet(6),
                cast(flags),
                W::ArrayLen,
                W::End,
                W::LocalSet(13),
            ]);
            start(class, c);
            c.extend([
                W::LocalGet(13),
                W::I32Const(32),
                W::LocalGet(13),
                W::I32Const(32),
                W::I32GtU,
                W::Select,
                W::ArrayNewDefault(flags),
                store(class, 6),
            ]);
            c.extend([W::LocalGet(13), W::If(BlockType::Empty)]);
            field(class, 6, 0, c);
            c.extend([
                cast(flags),
                W::I32Const(0),
                W::LocalGet(6),
                cast(flags),
                W::I32Const(0),
                W::LocalGet(13),
                W::ArrayCopy {
                    array_type_index_dst: flags,
                    array_type_index_src: flags,
                },
                W::End,
            ]);
            c.extend([
                W::LocalGet(8),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::LocalGet(7),
                W::LocalSet(8),
                W::End,
            ]);
            for i in 7..=10 {
                if i == 10 {
                    field(class, 6, 0, c);
                    c.extend([
                        cast(flags),
                        W::I32Const(8),
                        W::ArrayGetU(flags),
                        W::If(BlockType::Empty),
                    ])
                }
                c.extend([
                    W::LocalGet(i),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                let (date, init) = collections::constructor(class, Builtin::Date, "(J)V", l)?;
                c.extend([
                    W::StructNewDefault(date),
                    W::LocalTee(12),
                    W::LocalGet(i),
                    W::Call(virtual_call(Builtin::Date, "getTime", "()J", l)?),
                    W::Call(init),
                ]);
                set(class, i, W::LocalGet(12), c);
                c.push(W::End);
                if i == 10 {
                    c.push(W::End)
                }
            }
            return Ok(vec![R, I]);
        }
        "getClient" => field(class, 2, 0, c),
        "getServer" => field(class, 3, 0, c),
        "getSessionKeyType" => {
            valid(class, l, c);
            field(class, 5, 0, c)
        }
        "getSessionKey" | "getFlags" | "getClientAddresses" => {
            let session = m.name == "getSessionKey";
            let (i, desc) = match m.name {
                "getSessionKey" => {
                    valid(class, l, c);
                    (4, "[B")
                }
                "getFlags" => (6, "[Z"),
                _ => (11, A),
            };
            field(class, i, 0, c);
            c.push(W::LocalSet(1));
            crypto::clone_array(l.classes.load(desc)?, 1, 2, 3, true, c);
            c.push(W::LocalGet(2));
            if session {
                c.push(W::I32Const(0));
                field(class, 5, 0, c);
                if l.classes.target_release() >= 9 {
                    c.push(W::StructNew(
                        l.builtin_instance(Builtin::Kerberos(EncryptionKey)),
                    ))
                } else {
                    c.extend([
                        NIL,
                        W::I32Const(0),
                        W::StructNew(l.builtin_instance(Builtin::Kerberos(KerberosKey))),
                    ])
                }
            }
            return Ok(vec![R, R, I]);
        }
        "getStartTime" | "getAuthTime" | "getEndTime" | "getRenewTill" => {
            let i = match m.name {
                "getStartTime" => 8,
                "getAuthTime" => 7,
                "getEndTime" => 9,
                _ => 10,
            };
            field(class, i, 0, c);
            c.extend([W::RefIsNull, W::If(BlockType::Result(R)), NIL, W::Else]);
            field(class, i, 0, c);
            c.extend([
                W::Call(virtual_call(
                    Builtin::Date,
                    "clone",
                    "()Ljava/lang/Object;",
                    l,
                )?),
                W::End,
            ]);
        }
        "isCurrent" => {
            field(class, 9, 0, c);
            c.extend([
                W::RefIsNull,
                W::If(BlockType::Result(I)),
                W::I32Const(0),
                W::Else,
                W::Call(static_call(
                    class,
                    Builtin::System,
                    "currentTimeMillis",
                    "()J",
                    l,
                )?),
            ]);
            field(class, 9, 0, c);
            c.extend([
                W::Call(virtual_call(Builtin::Date, "getTime", "()J", l)?),
                W::I64LeS,
                W::End,
            ])
        }
        "refresh" => throw(REFRESH_FAILED, l, c),
        _ => {
            let i = match m.name {
                "isForwardable" => 1,
                "isForwarded" => 2,
                "isProxiable" => 3,
                "isProxy" => 4,
                "isPostdated" => 6,
                "isRenewable" => 8,
                "isInitial" => 9,
                _ => unreachable!(),
            };
            field(class, 6, 0, c);
            c.extend([
                W::RefIsNull,
                W::If(BlockType::Result(I)),
                W::I32Const(0),
                W::Else,
            ]);
            field(class, 6, 0, c);
            c.extend([cast(flags), W::I32Const(i), W::ArrayGetU(flags), W::End])
        }
    }
    Ok(vec![])
}
