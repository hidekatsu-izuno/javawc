//! JDBC parameters are indexed from one. Store exactly the records exposed by getParams.
use super::*;
fn boxed<R: Read + Seek>(class: u32, p: Primitive, l: &mut Linker<R>) -> Result<W<'static>> {
    Ok(W::Call(static_call(
        class,
        Builtin::Wrapper(p),
        "valueOf",
        &p.factory_descriptor(),
        l,
    )?))
}
fn new_map<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    create_collection(
        class,
        PARAMS,
        Builtin::Collections(Coll::Hashtable),
        1,
        l,
        c,
    )
}
pub(super) fn emit<R: Read + Seek>(
    name: &str,
    desc: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match name {
        "initParams" => {
            new_map(class, l, c)?;
            return Ok(vec![PAYLOAD]);
        }
        "clearParameters" => {
            field(class, PARAMS, 0, c);
            c.push(W::LocalSet(1));
            nonnull(1, l, c);
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(MAP, "clear", "()V", l)?),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        "getParams" => return values(class, l, c),
        _ => {}
    }
    // Named bindings and the JDBC 4 stream overloads are not supported by BaseRowSet.
    if !desc.starts_with("(I")
        || matches!(
            name,
            "setURL" | "setSQLXML" | "setRowId" | "setNString" | "setNClob" | "setNCharacterStream"
        )
        || name.ends_with("Stream") && !desc.ends_with(";I)V")
        || matches!(name, "setBlob" | "setClob") && !desc.starts_with("(ILjava/sql/")
    {
        fail(UNSUPPORTED, "Feature not supported", l, c);
        return Ok(vec![]);
    }
    c.extend([W::LocalGet(1), W::I32Const(1), W::I32LtS]);
    reject("Invalid Parameter Index", l, c);
    field(class, PARAMS, 0, c);
    c.push(W::RefIsNull);
    reject(&format!("Set initParams() before {name}"), l, c);
    field(class, PARAMS, 0, c);
    let int = boxed(class, Primitive::Int, l)?;
    c.extend([W::LocalGet(1), int.clone()]);
    let mut locals = vec![];
    let count = match name {
        "setNull" => {
            c.extend([NIL, W::LocalGet(2), int.clone()]);
            if desc.contains("String;") {
                c.push(W::LocalGet(3));
                3
            } else {
                2
            }
        }
        "setAsciiStream" | "setBinaryStream" | "setUnicodeStream" | "setCharacterStream" => {
            c.extend([W::LocalGet(2), W::LocalGet(3), int.clone()]);
            if name == "setCharacterStream" {
                2
            } else {
                c.extend([
                    W::I32Const(match name {
                        "setAsciiStream" => 2,
                        "setBinaryStream" => 1,
                        _ => 0,
                    }),
                    int.clone(),
                ]);
                3
            }
        }
        "setDate" | "setTime" | "setTimestamp" if desc.contains("Calendar;") => {
            c.extend([W::LocalGet(2), W::LocalGet(3)]);
            2
        }
        "setObject" if desc.ends_with("I)V") => {
            c.extend([W::LocalGet(2), W::LocalGet(3), int.clone()]);
            if desc.ends_with("II)V") {
                c.extend([W::LocalGet(4), int.clone()]);
                3
            } else {
                2
            }
        }
        "setRef" | "setBlob" | "setClob" | "setArray" => {
            let target = format!("javax/sql/rowset/serial/Serial{}", &name[3..]);
            if let Some(wrapper) = Builtin::by_name(&target) {
                let (ty, init) =
                    collections::constructor(class, wrapper, &desc.replacen("(I", "(", 1), l)?;
                c.extend([
                    W::StructNewDefault(ty),
                    W::LocalTee(3),
                    W::LocalGet(2),
                    W::Call(init),
                    W::LocalGet(3),
                ]);
                locals.push(PAYLOAD);
            } else {
                fail(UNSUPPORTED, "Feature not supported", l, c);
                return Ok(vec![]);
            }
            1
        }
        _ => {
            c.push(W::LocalGet(2));
            if let Some(p) = Primitive::of(desc.as_bytes()[2]) {
                c.push(boxed(class, p, l)?)
            }
            1
        }
    };
    if count > 1 {
        c.push(W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/Object;")?,
            array_size: count,
        })
    }
    c.extend([
        W::Call(virtual_call(
            MAP,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::Drop,
    ]);
    Ok(locals)
}
fn values<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = l.classes.load("[Ljava/lang/Object;")?;
    field(class, PARAMS, 0, c);
    c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    new_map(class, l, c)?;
    c.push(W::End);
    field(class, PARAMS, 0, c);
    c.extend([
        W::Call(virtual_call(MAP, "size", "()I", l)?),
        l.new_array(array),
        W::LocalSet(1),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(2),
    ]);
    field(class, PARAMS, 0, c);
    c.extend([
        W::LocalGet(2),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(2),
        boxed(class, Primitive::Int, l)?,
        W::Call(virtual_call(
            MAP,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::LocalTee(3),
        W::RefIsNull,
    ]);
    reject_number(class, "missing parameter: ", 2, l, c)?;
    c.extend([
        W::LocalGet(3),
        W::ArraySet(array),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
    ]);
    Ok(vec![PAYLOAD, INT, PAYLOAD])
}
