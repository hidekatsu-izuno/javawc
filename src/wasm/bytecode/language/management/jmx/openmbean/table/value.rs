use super::*;

pub(super) fn emit<R: Read + Seek>(
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITER: Builtin = Builtin::Collections(Coll::Iterator);
    let equal = matches!(op, Op::Equal);
    if matches!(op, Op::Text) {
        c.extend([
            W::LocalGet(0),
            W::Call(virtual_call(
                Builtin::Object,
                "getClass",
                "()Ljava/lang/Class;",
                l,
            )?),
            W::Call(virtual_call(Builtin::Class, "getName", TEXT, l)?),
            W::Call(word("(tabularType=", l)),
        ]);
        field(class, TYPE, 0, c);
        c.extend([
            W::Call(virtual_call(TABLE, "toString", TEXT, l)?),
            W::Call(word(",contents=", l)),
        ]);
        field(class, CONTENTS, 0, c);
        c.extend([
            W::Call(l.object_to_string()?),
            W::Call(word(")", l)),
            W::Call(l.concatenate_strings(6)),
        ]);
        return Ok(vec![]);
    }
    if equal {
        let api = l.classes.load_builtin(API);
        c.push(W::LocalGet(1));
        l.type_test(api, c);
        composite::reject(c);
        c.extend([
            W::LocalGet(0),
            W::Call(virtual_call(SELF, "getTabularType", TYPE_DESC, l)?),
            W::LocalGet(1),
            W::Call(virtual_call(API, "getTabularType", TYPE_DESC, l)?),
            W::Call(virtual_call(TABLE, "equals", TEST, l)?),
        ]);
        composite::reject(c);
        c.extend([
            W::LocalGet(0),
            W::Call(virtual_call(SELF, "size", SIZE, l)?),
            W::LocalGet(1),
            W::Call(virtual_call(API, "size", SIZE, l)?),
            W::I32Eq,
        ]);
        composite::reject(c);
        field(class, CONTENTS, 0, c);
        c.push(W::Call(virtual_call(MAP, "values", VALUES, l)?));
    } else {
        field(class, TYPE, 0, c);
        c.extend([
            W::Call(virtual_call(TABLE, "hashCode", SIZE, l)?),
            W::LocalSet(3),
            W::LocalGet(0),
            W::Call(virtual_call(SELF, "values", VALUES, l)?),
        ]);
    }
    c.extend([
        W::Call(virtual_call(
            COLLECTION,
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    if equal {
        c.push(W::LocalGet(1));
    }
    c.extend([
        W::LocalGet(2),
        W::Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", l)?),
    ]);
    if equal {
        c.push(W::Call(virtual_call(API, "containsValue", HAS_ROW, l)?));
        composite::reject(c);
    } else {
        c.extend([
            W::Call(virtual_call(Builtin::Object, "hashCode", SIZE, l)?),
            W::LocalGet(3),
            W::I32Add,
            W::LocalSet(3),
        ]);
    }
    c.extend([
        W::Br(0),
        W::End,
        W::End,
        if equal {
            W::I32Const(1)
        } else {
            W::LocalGet(3)
        },
    ]);
    Ok(if equal {
        vec![PAYLOAD]
    } else {
        vec![PAYLOAD, PAYLOAD, INT]
    })
}
