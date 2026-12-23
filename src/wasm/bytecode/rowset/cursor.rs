use super::*;
pub(super) fn valid<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, POS, 0, c);
    c.extend([W::I32Const(1), W::I32Sub]);
    size(class, l, c)?;
    c.push(W::I32GeU);
    reject(l, c);
    Ok(())
}
fn list_call<R: Read + Seek>(name: &str, sig: &str, l: &mut Linker<R>) -> Result<W<'static>> {
    Ok(W::Call(virtual_call(LIST, name, sig, l)?))
}
pub(super) fn notify<R: Read + Seek>(
    class: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let call = l
        .virtual_call(
            class,
            &MethodRef {
                class: BASE.name().into(),
                name: name.into(),
                descriptor: "()V".into(),
            },
            false,
        )?
        .0;
    c.extend([W::LocalGet(0), W::Call(call)]);
    Ok(())
}
fn flag<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    current(class, FLAGS, l, c)?;
    c.push(W::Call(virtual_call(
        Builtin::Number,
        "intValue",
        "()I",
        l,
    )?));
    Ok(())
}
fn change_flag<R: Read + Seek>(
    class: u32,
    value: i32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, FLAGS, 0, c);
    field(class, POS, 0, c);
    c.extend([W::I32Const(1), W::I32Sub]);
    if value == 0 {
        c.push(W::I32Const(0));
    } else {
        flag(class, l, c)?;
        c.extend([
            W::I32Const(value),
            if value < 0 { W::I32And } else { W::I32Or },
        ]);
    }
    c.extend([
        W::Call(static_call(
            class,
            Builtin::Wrapper(Primitive::Int),
            "valueOf",
            "(I)Ljava/lang/Integer;",
            l,
        )?),
        list_call("set", "(ILjava/lang/Object;)Ljava/lang/Object;", l)?,
        W::Drop,
    ]);
    Ok(())
}
fn remove_current<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    for idx in [ROWS, ORIGINALS, FLAGS] {
        field(class, idx, 0, c);
        field(class, POS, 0, c);
        c.extend([
            W::I32Const(1),
            W::I32Sub,
            list_call("remove", "(I)Ljava/lang/Object;", l)?,
            W::Drop,
        ])
    }
    Ok(())
}
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let Method(_, name, desc) = m;
    let mut locals = vec![];
    match name {
        "size" => size(class, l, c)?,
        "getRow" => {
            field(class, rowbase::DELETED, 0, c);
            c.push(W::If(BlockType::Empty));
            field(class, POS, 0, c);
            c.extend([W::Return, W::End]);
            field(class, POS, 0, c);
            size(class, l, c)?;
            c.extend([
                W::I32GtS,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
            field(class, POS, 0, c)
        }
        "isBeforeFirst" | "isAfterLast" | "isFirst" | "isLast" => {
            size(class, l, c)?;
            c.extend([
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
            field(class, POS, 0, c);
            match name {
                "isBeforeFirst" => c.push(W::I32Eqz),
                "isFirst" => c.extend([W::I32Const(1), W::I32Eq]),
                _ => {
                    size(class, l, c)?;
                    c.push(if name == "isLast" {
                        W::I32Eq
                    } else {
                        W::I32GtS
                    })
                }
            }
        }
        "next" | "previous" | "first" | "last" | "absolute" | "relative" | "beforeFirst"
        | "afterLast" => {
            let tmp = if desc.starts_with("(I") { 2 } else { 1 };
            locals.push(I);
            threads::store(class, 0, BUFFER, NIL, c);
            threads::store(class, 0, INSERT, W::I32Const(0), c);
            match name {
                "beforeFirst" => c.push(W::I32Const(0)),
                "first" => c.push(W::I32Const(1)),
                "last" | "afterLast" => {
                    size(class, l, c)?;
                    if name == "afterLast" {
                        c.extend([W::I32Const(1), W::I32Add])
                    }
                }
                "absolute" => {
                    c.extend([W::LocalGet(1), W::I32Eqz]);
                    reject(l, c);
                    c.extend([
                        W::LocalGet(1),
                        W::I32Const(0),
                        W::I32LtS,
                        W::If(BlockType::Result(I)),
                    ]);
                    size(class, l, c)?;
                    c.extend([
                        W::I32Const(1),
                        W::I32Add,
                        W::LocalGet(1),
                        W::I32Add,
                        W::Else,
                        W::LocalGet(1),
                        W::End,
                    ])
                }
                _ => {
                    field(class, POS, 0, c);
                    c.extend([
                        match name {
                            "next" => W::I32Const(1),
                            "previous" => W::I32Const(-1),
                            _ => W::LocalGet(1),
                        },
                        W::I32Add,
                    ]);
                }
            }
            c.extend([
                W::LocalTee(tmp),
                W::I32Const(0),
                W::I32LtS,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::LocalSet(tmp),
                W::End,
                W::LocalGet(tmp),
            ]);
            size(class, l, c)?;
            c.extend([W::I32GtS, W::If(BlockType::Empty)]);
            size(class, l, c)?;
            c.extend([W::I32Const(1), W::I32Add, W::LocalSet(tmp), W::End]);
            threads::store(class, 0, POS, W::LocalGet(tmp), c);
            if matches!(name, "first" | "last" | "next" | "previous") {
                // Expose each candidate to the predicate before notifying listeners.
                c.extend([
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(tmp),
                    W::I32Const(1),
                    W::I32Sub,
                ]);
                size(class, l, c)?;
                c.extend([W::I32GeU, W::BrIf(1)]);
                flag(class, l, c)?;
                c.extend([W::I32Const(4), W::I32And, W::I32Eqz]);
                field(class, rowbase::DELETED, 0, c);
                c.extend([W::I32Or, W::If(BlockType::Empty)]);
                if m.0 == Filtered {
                    field(class, FILTER, 0, c);
                    c.extend([W::RefIsNull, W::BrIf(2)]);
                    field(class, FILTER, 0, c);
                    c.extend([
                        W::LocalGet(0),
                        W::Call(virtual_call(
                            api("javax/sql/rowset/Predicate"),
                            "evaluate",
                            "(Ljavax/sql/RowSet;)Z",
                            l,
                        )?),
                        W::BrIf(2),
                    ]);
                } else {
                    c.push(W::Br(2));
                }
                c.extend([
                    W::End,
                    W::LocalGet(tmp),
                    W::I32Const(if matches!(name, "first" | "next") {
                        1
                    } else {
                        -1
                    }),
                    W::I32Add,
                    W::LocalSet(tmp),
                ]);
                threads::store(class, 0, POS, W::LocalGet(tmp), c);
                c.extend([W::Br(0), W::End, W::End]);
            }
            notify(class, "notifyCursorMoved", l, c)?;
            if desc.ends_with("Z") {
                c.extend([W::LocalGet(tmp), W::I32Const(1), W::I32Sub]);
                size(class, l, c)?;
                c.push(W::I32LtU)
            }
        }
        "moveToInsertRow" => {
            c.extend([W::LocalGet(0), cast(class)]);
            count(class, l, c)?;
            c.extend([W::ArrayNewDefault(l.classes.load(ROW)?), set(class, BUFFER)]);
            threads::store(class, 0, INSERT, W::I32Const(1), c)
        }
        "moveToCurrentRow" => {
            field(class, INSERT, 0, c);
            c.push(W::If(BlockType::Empty));
            threads::store(class, 0, BUFFER, NIL, c);
            threads::store(class, 0, INSERT, W::I32Const(0), c);
            c.push(W::End);
        }
        "cancelRowUpdates" => {
            field(class, INSERT, 0, c);
            reject(l, c);
            valid(class, l, c)?;
            threads::store(class, 0, BUFFER, NIL, c);
        }
        "insertRow" => {
            field(class, INSERT, 0, c);
            c.push(W::I32Eqz);
            reject(l, c);
            // Insertion clamps the cursor against the old row count. Update ROWS last.
            for idx in [ORIGINALS, FLAGS, ROWS] {
                field(class, idx, 0, c);
                field(class, POS, 0, c);
                size(class, l, c)?;
                c.push(W::I32GtS);
                c.push(W::If(BlockType::Result(I)));
                size(class, l, c)?;
                c.push(W::Else);
                field(class, POS, 0, c);
                c.push(W::End);
                match idx {
                    ROWS | ORIGINALS => field(class, BUFFER, 0, c),
                    _ => c.extend([
                        W::I32Const(1),
                        W::Call(static_call(
                            class,
                            Builtin::Wrapper(Primitive::Int),
                            "valueOf",
                            "(I)Ljava/lang/Integer;",
                            l,
                        )?),
                    ]),
                }
                c.push(list_call("add", "(ILjava/lang/Object;)V", l)?);
            }
            c.extend([W::LocalGet(0), cast(class)]);
            count(class, l, c)?;
            c.extend([W::ArrayNewDefault(l.classes.load(ROW)?), set(class, BUFFER)]);
            notify(class, "notifyRowChanged", l, c)?;
        }
        "rowInserted" | "rowUpdated" | "rowDeleted" => {
            valid(class, l, c)?;
            flag(class, l, c)?;
            c.extend([
                W::I32Const(match name {
                    "rowInserted" => 1,
                    "rowUpdated" => 2,
                    _ => 4,
                }),
                W::I32And,
                W::I32Eqz,
                W::I32Eqz,
            ])
        }
        "updateRow" | "refreshRow" | "setOriginalRow" => {
            field(class, INSERT, 0, c);
            reject(l, c);
            valid(class, l, c)?;
            if name == "setOriginalRow" {
                flag(class, l, c)?;
                c.extend([W::I32Const(4), W::I32And, W::If(BlockType::Empty)]);
                remove_current(class, l, c)?;
                threads::store(class, 0, BUFFER, NIL, c);
                c.extend([W::Return, W::End]);
            }
            let target = if name == "setOriginalRow" {
                ORIGINALS
            } else {
                ROWS
            };
            if name == "updateRow" {
                field(class, BUFFER, 0, c);
                c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
            }
            field(class, target, 0, c);
            field(class, POS, 0, c);
            c.extend([W::I32Const(1), W::I32Sub]);
            match name {
                "updateRow" => field(class, BUFFER, 0, c),
                "refreshRow" => current(class, ORIGINALS, l, c)?,
                _ => current(class, ROWS, l, c)?,
            }
            c.extend([
                list_call("set", "(ILjava/lang/Object;)Ljava/lang/Object;", l)?,
                W::Drop,
            ]);
            if name == "setOriginalRow" {
                let array = l.classes.load(ROW)?;
                current(class, ROWS, l, c)?;
                c.extend([W::LocalTee(1), cast(array), W::ArrayLen]);
                count(class, l, c)?;
                c.extend([
                    W::LocalTee(2),
                    W::I32GtU,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    cast(array),
                    W::LocalGet(2),
                    NIL,
                    W::LocalGet(2),
                    W::ArrayFill(array),
                    W::End,
                ]);
                locals.extend([PAYLOAD, I]);
            }
            threads::store(class, 0, BUFFER, NIL, c);
            change_flag(
                class,
                match name {
                    "updateRow" => 2,
                    "refreshRow" => !2,
                    _ => 0,
                },
                l,
                c,
            )?;
            if name == "updateRow" {
                // A no-op update still notifies listeners, without marking the row dirty.
                c.push(W::End);
                notify(class, "notifyRowChanged", l, c)?;
            }
        }
        "undoInsert" | "undoUpdate" => {
            if name == "undoInsert" {
                field(class, INSERT, 0, c);
                reject(l, c);
            }
            valid(class, l, c)?;
            flag(class, l, c)?;
            c.extend([W::I32Const(1), W::I32And, W::I32Eqz]);
            reject(l, c);
            remove_current(class, l, c)?;
            threads::store(class, 0, BUFFER, NIL, c);
            notify(class, "notifyRowChanged", l, c)?;
        }
        "deleteRow" | "undoDelete" => {
            if name == "undoDelete" {
                field(class, rowbase::DELETED, 0, c);
                c.extend([W::I32Eqz, W::If(BlockType::Empty), W::Return, W::End]);
            }
            field(class, INSERT, 0, c);
            reject(l, c);
            valid(class, l, c)?;
            if name == "undoDelete" {
                flag(class, l, c)?;
                c.extend([
                    W::I32Const(4),
                    W::I32And,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
            }
            change_flag(class, if name == "deleteRow" { 4 } else { !4 }, l, c)?;
            notify(class, "notifyRowChanged", l, c)?;
        }
        "close" | "release" => {
            for idx in [ROWS, ORIGINALS, FLAGS] {
                field(class, idx, 0, c);
                c.push(list_call("clear", "()V", l)?)
            }
            threads::store(class, 0, POS, W::I32Const(0), c);
            threads::store(class, 0, BUFFER, NIL, c);
            if name == "close" {
                threads::store(class, 0, CLOSED, W::I32Const(1), c)
            }
        }
        "getJoinType" => c.push(W::I32Const(1)),
        "supportsInnerJoin" => c.push(W::I32Const(1)),
        "supportsCrossJoin"
        | "supportsFullJoin"
        | "supportsLeftOuterJoin"
        | "supportsRightOuterJoin" => c.push(W::I32Const(0)),
        "getSyncProvider" => c.extend([
            W::Call(concat::word(
                "com.sun.rowset.providers.RIOptimisticProvider",
                l,
            )),
            W::Call(static_call(
                class,
                Builtin::RowBase(rowbase::Class::Factory),
                "getInstance",
                "(Ljava/lang/String;)Ljavax/sql/rowset/spi/SyncProvider;",
                l,
            )?),
        ]),
        _ => throw(UNSUPPORTED, l, c),
    }
    Ok(locals)
}
