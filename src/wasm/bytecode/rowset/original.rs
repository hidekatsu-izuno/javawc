//! Rebuild the three parallel lists in one pass. Rows are copy-on-write,
//! so a snapshot can share the original cells without sharing cursor state.
use super::*;

pub(super) fn emit<R: Read + Seek>(
    name: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TARGET: u32 = 1;
    const INDEX: u32 = 2;
    const LIMIT: u32 = 3;
    const ROW: u32 = 4;
    const VALUES: u32 = 5;
    const BASELINE: u32 = 6;
    const STATUS: u32 = 7;
    let restore = name == "restoreOriginal";
    let single = name == "getOriginalRow";
    let target = if restore {
        c.extend([W::LocalGet(0), W::LocalSet(TARGET)]);
        class
    } else {
        create(Builtin::RowSet(Cached), TARGET, l, c)?;
        let ty = l.builtin_instance(Builtin::RowSet(Cached));
        c.push(cast(ty));
        field(class, META, 0, c);
        c.push(set(ty, META));
        if single {
            cursor::valid(class, l, c)?;
            c.extend([W::LocalGet(TARGET), cast(ty)]);
            field(class, rowbase::TYPE_MAP, 0, c);
            c.push(set(ty, rowbase::TYPE_MAP));
        }
        ty
    };
    let lists = [(ROWS, VALUES), (ORIGINALS, BASELINE), (FLAGS, STATUS)];
    for (slot, local) in lists {
        if restore {
            create(LIST, local, l, c)?;
            c.push(W::Drop);
        } else {
            field(target, slot, TARGET, c);
            c.push(W::LocalSet(local));
        }
    }
    if single {
        field(class, POS, 0, c);
        c.extend([
            W::LocalTee(LIMIT),
            W::I32Const(1),
            W::I32Sub,
            W::LocalSet(INDEX),
        ]);
    } else {
        size(class, l, c)?;
        c.push(W::LocalSet(LIMIT));
    }
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LIMIT),
        W::I32GeU,
        W::BrIf(1),
    ]);
    let get = virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?;
    if restore {
        field(class, FLAGS, 0, c);
        c.extend([
            W::LocalGet(INDEX),
            W::Call(get),
            W::Call(virtual_call(Builtin::Number, "intValue", "()I", l)?),
            W::I32Const(1),
            W::I32And,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
    }
    field(class, ORIGINALS, 0, c);
    c.extend([W::LocalGet(INDEX), W::Call(get), W::LocalSet(ROW)]);
    let add = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?;
    for (_, local) in lists {
        c.push(W::LocalGet(local));
        if local == STATUS {
            c.extend([
                W::I32Const(0),
                W::Call(static_call(
                    class,
                    Builtin::Wrapper(Primitive::Int),
                    "valueOf",
                    "(I)Ljava/lang/Integer;",
                    l,
                )?),
            ]);
        } else {
            c.push(W::LocalGet(ROW));
        }
        c.extend([W::Call(add), W::Drop]);
    }
    if restore {
        c.push(W::End);
    }
    end(INDEX, c);
    if restore {
        for (slot, local) in lists {
            threads::store(class, 0, slot, W::LocalGet(local), c);
        }
        threads::store(class, 0, POS, W::I32Const(0), c);
        threads::store(class, 0, INSERT, W::I32Const(0), c);
        threads::store(class, 0, BUFFER, NIL, c);
        cursor::notify(class, "notifyRowSetChanged", l, c)?;
    } else {
        c.push(W::LocalGet(TARGET));
    }
    Ok(vec![PAYLOAD, I, I, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD])
}
