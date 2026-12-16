//! Materialize a forward-only JDBC cursor before replacing a disconnected row set.
use super::*;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    desc: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let from = desc.ends_with("I)V");
    let meta = if from { 3 } else { 2 };
    let width = meta + 1;
    let col = meta + 2;
    let row = meta + 3;
    let rows = meta + 4;
    let originals = meta + 5;
    let flags = meta + 6;
    let snapshot = meta + 7;
    let numeric = meta + 8;
    let array = l.classes.load(ROW)?;
    let rs = api(RESULT);
    let next = virtual_call(rs, "next", "()Z", l)?;
    c.extend([W::LocalGet(1), W::RefIsNull]);
    reject(l, c);
    if from {
        c.extend([W::LocalGet(2), W::I32Const(1), W::I32LtS]);
        reject(l, c);
        c.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(2),
            W::I32Const(1),
            W::I32Eq,
            W::BrIf(1),
            W::LocalGet(1),
            W::Call(next),
            W::I32Eqz,
        ]);
        reject(l, c);
        c.extend([
            W::LocalGet(2),
            W::I32Const(1),
            W::I32Sub,
            W::LocalSet(2),
            W::Br(0),
            W::End,
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            rs,
            "getMetaData",
            "()Ljava/sql/ResultSetMetaData;",
            l,
        )?),
        W::LocalTee(meta),
        W::Call(virtual_call(api(META_API), "getColumnCount", "()I", l)?),
        W::LocalSet(width),
    ]);
    // A driver's metadata can become invalid when the statement closes.
    // Snapshot it before fetching rows and only publish a fully read result.
    let metadata = Builtin::RowMeta(crate::wasm::bytecode::rowmeta::Class::Metadata);
    create(metadata, snapshot, l, c)?;
    c.extend([
        W::LocalGet(width),
        W::Call(virtual_call(metadata, "setColumnCount", "(I)V", l)?),
    ]);
    begin(col, width, c);
    for &(name, ty) in xml::COLUMNS {
        let prefix = if ty == "Z" || name == "Nullable" {
            "is"
        } else {
            "get"
        };
        for local in [snapshot, meta] {
            c.extend([
                W::LocalGet(local),
                W::LocalGet(col),
                W::I32Const(1),
                W::I32Add,
            ]);
        }
        c.push(W::Call(virtual_call(
            api(META_API),
            &format!("{prefix}{name}"),
            &format!("(I){ty}"),
            l,
        )?));
        if matches!(name, "ColumnDisplaySize" | "Precision" | "Scale") {
            c.extend([
                W::LocalTee(numeric),
                W::I32Const(0),
                W::I32LtS,
                W::If(BlockType::Result(I)),
                W::I32Const(0),
                W::Else,
                W::LocalGet(numeric),
                W::End,
            ]);
        }
        c.push(W::Call(virtual_call(
            metadata,
            &format!("set{name}"),
            &format!("(I{ty})V"),
            l,
        )?));
    }
    end(col, c);
    for list in [rows, originals, flags] {
        create(LIST, list, l, c)?;
        c.push(W::Drop);
    }
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        W::Call(next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(width),
        W::ArrayNewDefault(array),
        W::LocalSet(row),
        W::I32Const(0),
        W::LocalSet(col),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(col),
        W::LocalGet(width),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(row),
        cast(array),
        W::LocalGet(col),
        W::LocalGet(1),
        W::LocalGet(col),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(col),
        W::Call(virtual_call(rs, "getObject", "(I)Ljava/lang/Object;", l)?),
        W::ArraySet(array),
        W::Br(0),
        W::End,
        W::End,
    ]);
    for list in [rows, originals, flags] {
        c.push(W::LocalGet(list));
        if list == flags {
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
            // Updates copy the row before writing a column.
            c.push(W::LocalGet(row));
        }
        c.extend([
            W::Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?),
            W::Drop,
        ]);
    }
    c.extend([W::Br(0), W::End, W::End]);
    for (idx, local) in [
        (META, snapshot),
        (ROWS, rows),
        (ORIGINALS, originals),
        (FLAGS, flags),
    ] {
        threads::store(class, 0, idx, W::LocalGet(local), c);
    }
    for idx in [POS, INSERT, WAS_NULL] {
        threads::store(class, 0, idx, W::I32Const(0), c);
    }
    threads::store(class, 0, BUFFER, NIL, c);
    cursor::notify(class, "notifyRowSetChanged", l, c)?;
    Ok(vec![
        PAYLOAD, I, I, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, I,
    ])
}
