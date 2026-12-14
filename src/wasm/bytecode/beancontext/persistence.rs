//! Object-stream hooks for child pairs, service registrations and listener collections.
use super::*;

pub(super) fn emit<R: Read + Seek>(
    method: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let Method(kind, name, _, _) = method;
    let services = kind == ServicesSupport;
    let children = matches!(name, "writeChildren" | "readChildren");
    if !services && name.starts_with("bcsPre") {
        return Ok(vec![]);
    }
    let write = matches!(
        name,
        "serialize" | "writeChildren" | "bcsPreSerializationHook"
    );
    let out = Builtin::ObjectOutputStream;
    let input = Builtin::ObjectInputStream;
    let pairs = services || children;
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let snapshot = if pairs { 2 } else { 3 };
    let index = snapshot + 1;
    let count = index + 1;
    let item = count + 1;
    let locals = vec![PAYLOAD, INT, INT, PAYLOAD];
    let source = if services { PROVIDERS } else { CHILDREN };
    // Child count lives in the context itself, unlike the count prefix on
    // collections and service registrations.
    if write || children {
        if pairs {
            field(class, source, 0, c);
            c.push(call(MAP, "keySet", "()Ljava/util/Set;", l)?);
        } else {
            c.push(W::LocalGet(2));
        }
        c.extend([
            call(COLLECTION, "toArray", "()[Ljava/lang/Object;", l)?,
            W::LocalSet(snapshot),
        ]);
        let serializable = l.classes.load_builtin(Builtin::Serializable);
        let read_item = [
            W::LocalGet(snapshot),
            cast(array),
            W::LocalGet(index),
            W::ArrayGet(array),
            W::LocalSet(item),
        ];
        c.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(index),
            W::LocalGet(snapshot),
            cast(array),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
        ]);
        c.extend(read_item.clone());
        if services {
            field(class, source, 0, c);
            c.extend([W::LocalGet(item), call(MAP, "get", GET, l)?]);
        } else {
            c.push(W::LocalGet(item));
        }
        l.type_test(serializable, c);
        c.extend([
            W::If(BlockType::Empty),
            W::LocalGet(snapshot),
            cast(array),
            W::LocalGet(count),
            W::LocalGet(item),
            W::ArraySet(array),
            W::LocalGet(count),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(count),
            W::End,
            W::LocalGet(index),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(index),
            W::Br(0),
            W::End,
            W::End,
            W::I32Const(0),
            W::LocalSet(index),
        ]);
    }
    if !children {
        c.push(W::LocalGet(1));
        if write {
            c.extend([W::LocalGet(count), call(out, "writeInt", "(I)V", l)?]);
        } else {
            c.extend([call(input, "readInt", "()I", l)?, W::LocalSet(count)]);
        }
    }
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(count),
        W::I32GeS,
        W::BrIf(1),
    ]);
    if write {
        let put = call(out, "writeObject", "(Ljava/lang/Object;)V", l)?;
        c.extend([
            W::LocalGet(1),
            W::LocalGet(snapshot),
            cast(array),
            W::LocalGet(index),
            W::ArrayGet(array),
            W::LocalTee(item),
            put.clone(),
        ]);
        if pairs {
            c.push(W::LocalGet(1));
            field(class, source, 0, c);
            c.extend([W::LocalGet(item), call(MAP, "get", GET, l)?, put]);
        }
    } else {
        let get = call(input, "readObject", "()Ljava/lang/Object;", l)?;
        if pairs {
            field(class, source, 0, c);
            c.extend([
                W::LocalGet(1),
                get.clone(),
                W::LocalGet(1),
                get,
                call(MAP, "put", PUT, l)?,
                W::Drop,
            ]);
        } else {
            c.extend([
                W::LocalGet(2),
                W::LocalGet(1),
                get,
                call(COLLECTION, "add", HAS, l)?,
                W::Drop,
            ]);
        }
    }
    c.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(locals)
}
