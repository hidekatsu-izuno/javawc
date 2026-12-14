use super::*;
pub(super) fn emit<Rd: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<Rd>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match m.name {
        "<init>" => {
            nonnull(1, l, c);
            set(class, 0, W::LocalGet(1), c);
            if m.owner == DelegationPermission {
                for op in [2, 3] {
                    start(class, c);
                    normalize(op, Some(1), W::I32Const(0), l, c)?;
                    c.push(store(class, op as u32 + 2))
                }
            } else {
                nonnull(2, l, c);
                start(class, c);
                normalize(4, Some(2), W::I32Const(0), l, c)?;
                c.push(store(class, 1));
                for (name, mask) in [("initiate", 1), ("accept", 2), ("initiate,accept", 3)] {
                    field(class, 1, 0, c);
                    c.extend([
                        lit(name, l),
                        W::Call(l.string_equals()),
                        W::If(BlockType::Empty),
                    ]);
                    set(class, 2, W::I32Const(mask), c);
                    c.push(W::End)
                }
            }
        }
        "getActions" => field(class, 1, 0, c),
        "implies" => {
            c.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(class)),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
            field(class, 2, 0, c);
            field(class, 2, 1, c);
            c.push(W::I32And);
            field(class, 2, 1, c);
            c.push(W::I32Eq);
            field(class, 0, 0, c);
            field(class, 0, 1, c);
            c.push(W::Call(l.string_equals()));
            field(class, 0, 0, c);
            c.extend([lit("*", l), W::Call(l.string_equals()), W::I32Or]);
            field(class, 2, 1, c);
            c.push(W::I32Eqz);
            field(class, 0, 1, c);
            c.extend([
                lit("@", l),
                W::Call(virtual_call(
                    Builtin::String,
                    "startsWith",
                    "(Ljava/lang/String;)Z",
                    l,
                )?),
                W::I32And,
            ]);
            field(class, 0, 0, c);
            field(class, 0, 1, c);
            c.extend([
                W::Call(virtual_call(
                    Builtin::String,
                    "endsWith",
                    "(Ljava/lang/String;)Z",
                    l,
                )?),
                W::I32And,
                W::I32Or,
                W::I32And,
            ])
        }
        "newPermissionCollection" => {
            let (map, ctor) = collections::constructor(
                class,
                Builtin::Collections(collections::Class::ConcurrentHashMap),
                "()V",
                l,
            )?;
            c.extend([
                W::StructNewDefault(map),
                W::LocalTee(1),
                W::Call(ctor),
                W::I32Const(0),
                W::LocalGet(1),
                W::StructNew(l.builtin_instance(Builtin::SecurityDomain(Domain::PermissionsHash))),
            ]);
            return Ok(vec![R]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
