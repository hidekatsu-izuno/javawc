use super::*;
const MAP: Builtin = Builtin::Collections(collections::Class::HashMap);
const TYPE: u32 = 14;
// Sparse storage makes setting an arbitrary column count independent of the
// number of columns the caller actually reads or populates.
pub(super) const FIELDS: &[ValType] = &[I, I, I, I, I, I, I, R, R, R, I, I, R, R, I, R];
const COLUMNS: &[&str] = &[
    "AutoIncrement",
    "CaseSensitive",
    "Searchable",
    "Currency",
    "Nullable",
    "Signed",
    "ColumnDisplaySize",
    "ColumnLabel",
    "ColumnName",
    "SchemaName",
    "Precision",
    "Scale",
    "TableName",
    "CatalogName",
    "ColumnType",
    "ColumnTypeName",
];

fn error<Rd: Read + Seek>(message: W<'static>, l: &mut Linker<Rd>, c: &mut Vec<W<'static>>) {
    let [cause, suppressed, detail, flags, trace, alloc] =
        exceptions::new_throwable(l.exception(SQL), NIL, message, false);
    c.extend([
        cause,
        suppressed,
        detail,
        flags,
        trace,
        NIL,
        W::I32Const(0),
        NIL,
        alloc,
        W::Throw(exceptions::TAG),
    ]);
}
fn check<Rd: Read + Seek>(message: &str, l: &mut Linker<Rd>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    error(lit(message, l), l, c);
    c.push(W::End)
}
fn validate<Rd: Read + Seek>(name: &str, l: &mut Linker<Rd>, c: &mut Vec<W<'static>>) {
    match name {
        "setColumnType" => {
            c.push(W::Block(BlockType::Empty));
            for &ty in api::VALUES {
                c.extend([W::LocalGet(2), W::I32Const(ty), W::I32Eq, W::BrIf(0)])
            }
            error(lit("Invalid SQL type for column", l), l, c);
            c.push(W::End)
        }
        "setNullable" => {
            c.extend([W::LocalGet(2), W::I32Const(2), W::I32GtU]);
            check(
                "Invalid nullable constant set. Must be either columnNoNulls, columnNullable or columnNullableUnknown",
                l,
                c,
            )
        }
        "setPrecision" | "setScale" | "setColumnDisplaySize" => {
            c.extend([W::LocalGet(2), W::I32Const(0), W::I32LtS]);
            check(
                match name {
                    "setPrecision" => "Invalid precision value. Cannot be less than zero",
                    "setScale" => "Invalid scale size. Cannot be less than zero",
                    _ => "Invalid column display size. Cannot be less than zero",
                },
                l,
                c,
            );
        }
        _ => {}
    }
}
pub(super) fn emit<Rd: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<Rd>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let Method(_, name, desc) = m;
    match name {
        "<init>" => return Ok(vec![]),
        "getColumnCount" => {
            field(class, 0, 0, c);
            return Ok(vec![]);
        }
        "setColumnCount" => {
            c.extend([W::LocalGet(1), W::I32Const(0), W::I32LeS]);
            check(
                "Invalid column count. Cannot be less or equal to zero",
                l,
                c,
            );
            let (map, ctor) = collections::constructor(class, MAP, "()V", l)?;
            c.extend([W::StructNewDefault(map), W::LocalTee(2), W::Call(ctor)]);
            for field_index in [0, 1] {
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1 + field_index),
                    W::StructSet {
                        struct_type_index: class,
                        field_index,
                    },
                ])
            }
            return Ok(vec![R]);
        }
        "unwrap" | "isWrapperFor" => {
            nonnull(1, l, c);
            c.extend([
                W::LocalGet(1),
                W::LocalGet(0),
                W::Call(virtual_call(
                    Builtin::Class,
                    "isInstance",
                    "(Ljava/lang/Object;)Z",
                    l,
                )?),
            ]);
            if name == "unwrap" {
                c.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    lit("unwrap failed for:", l),
                    W::LocalGet(1),
                    W::Call(virtual_call(Builtin::Class, "toString", TEXT, l)?),
                    W::Call(l.concatenate_strings(2)),
                    W::LocalSet(1),
                ]);
                error(W::LocalGet(1), l, c);
                c.extend([W::End, W::LocalGet(0)])
            }
            return Ok(vec![]);
        }
        _ => {}
    }
    validate(name, l, c);
    let setter = name.starts_with("set");
    let local = if setter { 3 } else { 2 };
    c.extend([W::LocalGet(1), W::I32Const(1), W::I32Sub]);
    field(class, 0, 0, c);
    c.extend([
        W::I32GeU,
        W::If(BlockType::Empty),
        lit("Invalid column index :", l),
        W::LocalGet(1),
        int_text(class, l)?,
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(local),
    ]);
    error(W::LocalGet(local), l, c);
    c.push(W::End);
    if matches!(name, "isReadOnly" | "isWritable" | "isDefinitelyWritable") {
        c.push(W::I32Const(i32::from(name != "isReadOnly")));
        return Ok(vec![R]);
    }
    let column = l.builtin_instance(Builtin::RowMeta(Column));
    let key = local + 1;
    field(class, 1, 0, c);
    c.extend([
        W::LocalGet(1),
        boxed(class, l)?,
        W::LocalTee(key),
        W::Call(virtual_call(
            MAP,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::LocalTee(local),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(column),
        W::LocalSet(local),
    ]);
    for field_index in [9, 12, 13] {
        c.extend([
            W::LocalGet(local),
            cast(column),
            lit("", l),
            W::StructSet {
                struct_type_index: column,
                field_index,
            },
        ])
    }
    field(class, 1, 0, c);
    c.extend([
        W::LocalGet(key),
        W::LocalGet(local),
        W::Call(virtual_call(
            MAP,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::Drop,
        W::End,
    ]);
    if name == "getColumnClassName" {
        for (v, s) in [
            (-7, "java.lang.Boolean"),
            (-6, "java.lang.Byte"),
            (-5, "java.lang.Long"),
            (-4, "byte[]"),
            (-3, "byte[]"),
            (-2, "byte[]"),
            (2, "java.math.BigDecimal"),
            (3, "java.math.BigDecimal"),
            (4, "java.lang.Integer"),
            (5, "java.lang.Short"),
            (6, "java.lang.Double"),
            (7, "java.lang.Float"),
            (8, "java.lang.Double"),
            (91, "java.sql.Date"),
            (92, "java.sql.Time"),
            (93, "java.sql.Timestamp"),
            (2004, "java.sql.Blob"),
            (2005, "java.sql.Clob"),
        ] {
            field(column, TYPE, local, c);
            c.extend([
                W::I32Const(v),
                W::I32Eq,
                W::If(BlockType::Empty),
                lit(s, l),
                W::Return,
                W::End,
            ])
        }
        c.push(lit("java.lang.String", l));
    } else {
        let field_index = COLUMNS
            .iter()
            .position(|&suffix| name.ends_with(suffix))
            .expect("row metadata property") as u32;
        if setter {
            c.extend([W::LocalGet(local), cast(column), W::LocalGet(2)]);
            if desc.contains(STRING) {
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Result(R)),
                    lit("", l),
                    W::Else,
                    W::LocalGet(2),
                    W::End,
                ])
            }
            c.push(W::StructSet {
                struct_type_index: column,
                field_index,
            })
        } else {
            field(column, field_index, local, c)
        }
    }
    Ok(vec![R, R])
}
const TEXT: &str = "()Ljava/lang/String;";
